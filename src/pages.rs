//! Routes, handlers and view models.

use std::sync::{Arc, LazyLock};

use askama::Template;
use axum::{
    extract::{Path, Query, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
    Router,
};
use chess_core::{Color, PieceType, Square};
use serde::Deserialize;

use crate::puzzle::{self, Game, Miss, Puzzle, State as GameState};

const SITE_CSS: &str = include_str!("../static/site.css");
const PLAY_JS: &str = include_str!("../static/play.js");
const ROBOTS_TXT: &str = include_str!("../static/robots.txt");
const FAVICON: &[u8] = include_bytes!("../static/favicon.ico");

/// Asset URLs carry a content hash, so they can be cached forever and still
/// change the moment the file does.
static CSS_HREF: LazyLock<String> =
    LazyLock::new(|| format!("/assets/site.css?v={:016x}", fnv1a(SITE_CSS.as_bytes())));
static JS_HREF: LazyLock<String> =
    LazyLock::new(|| format!("/assets/play.js?v={:016x}", fnv1a(PLAY_JS.as_bytes())));

const HOME_DESCRIPTION: &str = "Braidon Whatley is a founding engineer at SuperAPI in Melbourne \
    and a 2026 ASFA Future Leader, building the systems that connect payroll software, super \
    funds and the ATO.";
const PLAY_DESCRIPTION: &str = "Four forced checkmates to find, checked move by move by a chess \
    engine written in Rust.";

/// The most wrong attempts the page keeps count of.
const MAX_TRIES: u32 = 99;
/// Wrong attempts before the hint appears.
const TRIES_BEFORE_HINT: u32 = 2;

const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; \
    style-src 'self' https://fonts.googleapis.com; \
    font-src https://fonts.gstatic.com; \
    script-src 'self'; \
    img-src 'self'; \
    connect-src 'self'; \
    base-uri 'none'; \
    form-action 'none'; \
    frame-ancestors 'none'";

/// Settings read once at start-up.
#[derive(Clone, Debug)]
pub struct Config {
    /// The public origin, with no trailing slash. Used for canonical links.
    pub site_url: String,
}

impl Config {
    /// Read `SITE_URL`, falling back to the production origin.
    pub fn from_env() -> Config {
        match std::env::var("SITE_URL") {
            Ok(url) if !url.trim().is_empty() => Config {
                site_url: url.trim().trim_end_matches('/').to_string(),
            },
            _ => Config::default(),
        }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config {
            site_url: "https://braidonwhatley.com".to_string(),
        }
    }
}

/// The whole site as an Axum router.
pub fn app(config: Config) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/play", get(play_first))
        .route("/play/{id}", get(play))
        .route("/healthz", get(|| async { "ok" }))
        .route("/assets/site.css", get(site_css))
        .route("/assets/play.js", get(play_js))
        .route("/favicon.ico", get(favicon))
        .route("/robots.txt", get(robots_txt))
        .fallback(not_found)
        .layer(middleware::from_fn(security_headers))
        .with_state(Arc::new(config))
}

// ─── Shared page chrome ──────────────────────────────────────────────

/// What `base.html` needs from every page.
struct Page {
    title: String,
    description: &'static str,
    canonical: String,
    noindex: bool,
    css: &'static str,
    script: Option<&'static str>,
}

fn render(status: StatusCode, template: &impl Template) -> Response {
    match template.render() {
        Ok(html) => (status, Html(html)).into_response(),
        Err(error) => {
            eprintln!("template error: {error}");
            (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong.").into_response()
        }
    }
}

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    response
}

// ─── Home ────────────────────────────────────────────────────────────

#[derive(Template)]
#[template(path = "home.html")]
struct HomeTemplate {
    page: Page,
}

async fn home(State(config): State<Arc<Config>>) -> Response {
    let template = HomeTemplate {
        page: Page {
            title: "Braidon Whatley · Founding Engineer and Solution Architect".to_string(),
            description: HOME_DESCRIPTION,
            canonical: format!("{}/", config.site_url),
            noindex: false,
            css: &CSS_HREF,
            script: None,
        },
    };
    render(StatusCode::OK, &template)
}

// ─── Not found ───────────────────────────────────────────────────────

#[derive(Template)]
#[template(path = "not_found.html")]
struct NotFoundTemplate {
    page: Page,
}

async fn not_found(State(config): State<Arc<Config>>) -> Response {
    not_found_page(&config)
}

fn not_found_page(config: &Config) -> Response {
    let template = NotFoundTemplate {
        page: Page {
            title: "Page not found · Braidon Whatley".to_string(),
            description: HOME_DESCRIPTION,
            canonical: format!("{}/", config.site_url),
            noindex: true,
            css: &CSS_HREF,
            script: None,
        },
    };
    render(StatusCode::NOT_FOUND, &template)
}

// ─── The puzzle page ─────────────────────────────────────────────────

/// The whole game lives in the URL: the visitor's moves so far, the square
/// they have picked up, and how many attempts have gone wrong. Every field is
/// read leniently, so a mangled link falls back to a fresh board rather than
/// an error page.
#[derive(Debug, Default, Deserialize)]
struct PlayQuery {
    line: Option<String>,
    sel: Option<String>,
    tries: Option<String>,
}

impl PlayQuery {
    fn is_empty(&self) -> bool {
        self.line.is_none() && self.sel.is_none() && self.tries.is_none()
    }
}

#[derive(Template)]
#[template(path = "play.html")]
struct PlayTemplate {
    page: Page,
    puzzle: &'static Puzzle,
    /// The visitor's side, "White" or "Black".
    side: &'static str,
    moves_left: String,
    ranks: [char; 8],
    files: [char; 8],
    cells: Vec<Cell>,
    status: String,
    status_is_wrong: bool,
    hint: Option<&'static str>,
    solved_note: Option<String>,
    reset_href: String,
    again_href: String,
    next_href: String,
}

/// One square of the board, ready to paint.
struct Cell {
    square: String,
    dark: bool,
    piece: Option<PieceView>,
    /// Where clicking the square leads. `None` for squares that do nothing.
    href: Option<String>,
    selected: bool,
    target: bool,
    movable: bool,
    label: String,
}

struct PieceView {
    glyph: &'static str,
    white: bool,
}

async fn play_first(State(config): State<Arc<Config>>, Query(query): Query<PlayQuery>) -> Response {
    play_page(&config, puzzle::first(), &query)
}

async fn play(
    State(config): State<Arc<Config>>,
    Path(id): Path<String>,
    Query(query): Query<PlayQuery>,
) -> Response {
    match puzzle::find(&id) {
        Some(puzzle) => play_page(&config, puzzle, &query),
        None => not_found_page(&config),
    }
}

fn play_page(config: &Config, puzzle: &'static Puzzle, query: &PlayQuery) -> Response {
    let tries = query
        .tries
        .as_deref()
        .and_then(|tries| tries.parse::<u32>().ok())
        .unwrap_or(0)
        .min(MAX_TRIES);
    let line: Vec<&str> = query
        .line
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .filter(|uci| !uci.is_empty())
        .collect();

    let Ok(played) = Game::replay(puzzle, &line) else {
        // Not a line this puzzle allows. Start it again.
        return Redirect::to(&play_href(puzzle.id, &[], None, tries)).into_response();
    };

    // A failed attempt shows a fresh board with the reason and one more try
    // on the count. Everything else shows the position as played.
    let (game, tries, miss) = match played.state {
        GameState::Failed(miss) => (
            Game::start(puzzle),
            tries.saturating_add(1).min(MAX_TRIES),
            Some(miss),
        ),
        _ => (played, tries, None),
    };
    let solved = game.state == GameState::Solved;
    // The visitor plays whichever side the puzzle starts on.
    let side = side_name(Game::start(puzzle).board.side_to_move);

    let selected = query
        .sel
        .as_deref()
        .filter(|_| !solved)
        .filter(|square| puzzle::movable_squares(&game.board).contains(*square));

    let status = match miss {
        Some(Miss::Stalemate) => {
            "Stalemate. That's a draw, not a win, so the board is reset.".to_string()
        }
        Some(Miss::OutOfMoves) => {
            "Not the mating line. The board is reset, so try again.".to_string()
        }
        None if !game.history.is_empty() => numbered_moves(&game.history),
        None => format!(
            "Pick a {} piece, then its destination.",
            side.to_lowercase()
        ),
    };

    let moves_left = match game.moves_left() {
        1 => "1 move left".to_string(),
        n => format!("{n} moves left"),
    };
    let solved_note = solved.then(|| match tries {
        0 => "Solved on the first try. Show-off.".to_string(),
        1 => "Solved after 1 wrong try.".to_string(),
        n => format!("Solved after {n} wrong tries."),
    });

    let template = PlayTemplate {
        page: Page {
            title: format!("{} · Chess puzzle · Braidon Whatley", puzzle.title),
            description: PLAY_DESCRIPTION,
            canonical: format!("{}/play/{}", config.site_url, puzzle.id),
            noindex: !query.is_empty(),
            css: &CSS_HREF,
            script: Some(&JS_HREF),
        },
        puzzle,
        side,
        moves_left,
        ranks: ['8', '7', '6', '5', '4', '3', '2', '1'],
        files: ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'],
        cells: cells(&game, selected, tries),
        status,
        status_is_wrong: miss.is_some(),
        hint: (!solved && tries >= TRIES_BEFORE_HINT).then_some(puzzle.hint),
        solved_note,
        reset_href: play_href(puzzle.id, &[], None, tries),
        again_href: play_href(puzzle.id, &[], None, 0),
        next_href: play_href(puzzle::next_after(puzzle.id).id, &[], None, 0),
    };
    render(StatusCode::OK, &template)
}

/// The 64 squares, rank 8 first, each with the link that clicking it follows.
fn cells(game: &Game, selected: Option<&str>, tries: u32) -> Vec<Cell> {
    let playing = game.state == GameState::Playing;
    let movable = if playing {
        puzzle::movable_squares(&game.board)
    } else {
        Default::default()
    };
    let targets = selected
        .map(|from| puzzle::targets_from(&game.board, from))
        .unwrap_or_default();

    let mut cells = Vec::with_capacity(64);
    for rank in (0..8u8).rev() {
        for file in 0..8u8 {
            let at = Square::from_file_rank(file, rank);
            let square = at.to_algebraic();
            let piece = game.board.piece_at(at);

            let is_selected = selected == Some(square.as_str());
            let is_movable = movable.contains(&square);
            let target = targets.get(&square);

            let href = if is_selected {
                // Put the piece back down.
                Some(play_href(game.puzzle.id, &game.line, None, tries))
            } else if let Some(uci) = target {
                let mut line = game.line.clone();
                line.push(uci.clone());
                Some(play_href(game.puzzle.id, &line, None, tries))
            } else if is_movable {
                Some(play_href(game.puzzle.id, &game.line, Some(&square), tries))
            } else {
                None
            };

            let mut label = match piece {
                Some(piece) => format!(
                    "{square}, {} {}",
                    side_name(piece.color).to_lowercase(),
                    piece_name(piece.kind)
                ),
                None => format!("{square}, empty"),
            };
            if is_selected {
                label.push_str(", picked up");
            } else if target.is_some() {
                label.push_str(", move here");
            }

            cells.push(Cell {
                square,
                // a1 is dark: a square is dark when file + rank is even,
                // counting both from zero.
                dark: (file + rank) % 2 == 0,
                piece: piece.map(|piece| PieceView {
                    glyph: glyph(piece.kind),
                    white: piece.color == Color::White,
                }),
                href,
                selected: is_selected,
                target: target.is_some(),
                movable: is_movable,
                label,
            });
        }
    }
    cells
}

/// A link to a puzzle in a given state. Defaults are left out, so a fresh
/// board is just `/play/{id}`.
fn play_href(id: &str, line: &[String], selected: Option<&str>, tries: u32) -> String {
    let mut params = Vec::new();
    if !line.is_empty() {
        params.push(format!("line={}", line.join(",")));
    }
    if let Some(square) = selected.filter(|square| puzzle::is_square(square)) {
        params.push(format!("sel={square}"));
    }
    if tries > 0 {
        params.push(format!("tries={tries}"));
    }

    if params.is_empty() {
        format!("/play/{id}")
    } else {
        format!("/play/{id}?{}", params.join("&"))
    }
}

/// The moves so far as a score sheet line, e.g. `1. Qf5 Kh8  2. Qf8#`. The
/// visitor always moves first.
fn numbered_moves(history: &[String]) -> String {
    history
        .chunks(2)
        .enumerate()
        .map(|(index, pair)| format!("{}. {}", index + 1, pair.join(" ")))
        .collect::<Vec<_>>()
        .join("  ")
}

fn side_name(color: Color) -> &'static str {
    match color {
        Color::White => "White",
        Color::Black => "Black",
    }
}

fn piece_name(kind: PieceType) -> &'static str {
    match kind {
        PieceType::Pawn => "pawn",
        PieceType::Knight => "knight",
        PieceType::Bishop => "bishop",
        PieceType::Rook => "rook",
        PieceType::Queen => "queen",
        PieceType::King => "king",
    }
}

/// Both colours use the solid glyphs; the stylesheet tells them apart. The
/// trailing variation selector asks for the text form, so phones don't swap in
/// an emoji pawn.
fn glyph(kind: PieceType) -> &'static str {
    match kind {
        PieceType::Pawn => "\u{265F}\u{FE0E}",
        PieceType::Knight => "\u{265E}\u{FE0E}",
        PieceType::Bishop => "\u{265D}\u{FE0E}",
        PieceType::Rook => "\u{265C}\u{FE0E}",
        PieceType::Queen => "\u{265B}\u{FE0E}",
        PieceType::King => "\u{265A}\u{FE0E}",
    }
}

// ─── Static files ────────────────────────────────────────────────────

const CACHE_FOREVER: &str = "public, max-age=31536000, immutable";
const CACHE_A_DAY: &str = "public, max-age=86400";

fn file(content_type: &'static str, cache: &'static str, body: &'static [u8]) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, cache),
        ],
        body,
    )
        .into_response()
}

async fn site_css() -> Response {
    file(
        "text/css; charset=utf-8",
        CACHE_FOREVER,
        SITE_CSS.as_bytes(),
    )
}

async fn play_js() -> Response {
    file(
        "text/javascript; charset=utf-8",
        CACHE_FOREVER,
        PLAY_JS.as_bytes(),
    )
}

async fn favicon() -> Response {
    // The file is a PNG under the address browsers ask for by default.
    file("image/png", CACHE_A_DAY, FAVICON)
}

async fn robots_txt() -> Response {
    file(
        "text/plain; charset=utf-8",
        CACHE_A_DAY,
        ROBOTS_TXT.as_bytes(),
    )
}

/// FNV-1a, 64-bit. Not cryptographic; it only has to change when a file does.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_board_has_a_bare_link() {
        assert_eq!(play_href("battery", &[], None, 0), "/play/battery");
    }

    #[test]
    fn links_carry_the_line_the_selection_and_the_tries() {
        let line = ["f6f7".to_string()];
        assert_eq!(
            play_href("battery", &line, Some("e5"), 2),
            "/play/battery?line=f6f7&sel=e5&tries=2"
        );
    }

    #[test]
    fn links_drop_a_selection_that_is_not_a_square() {
        assert_eq!(
            play_href("battery", &[], Some("\"><script>"), 0),
            "/play/battery"
        );
    }

    #[test]
    fn a1_is_dark_and_h1_is_light() {
        let cells = cells(&Game::start(puzzle::first()), None, 0);
        let shade = |name: &str| {
            cells
                .iter()
                .find(|cell| cell.square == name)
                .map(|cell| cell.dark)
        };
        assert_eq!(cells.len(), 64);
        assert_eq!(cells[0].square, "a8");
        assert_eq!(cells[63].square, "h1");
        assert_eq!(shade("a1"), Some(true));
        assert_eq!(shade("h1"), Some(false));
    }

    #[test]
    fn moves_are_numbered_in_pairs() {
        let history = ["Qf5", "Kh8", "Qf8#"].map(String::from);
        assert_eq!(numbered_moves(&history), "1. Qf5 Kh8  2. Qf8#");
        assert_eq!(numbered_moves(&history[..1]), "1. Qf5");
    }

    #[test]
    fn the_hash_changes_with_the_content() {
        assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
    }
}
