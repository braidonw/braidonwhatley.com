//! End-to-end checks: real requests through the whole router.

use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    response::Response,
};
use braidonwhatley::{app, Config};
use tower::ServiceExt;

async fn get(path: &str) -> Response {
    app(Config::default())
        .oneshot(
            Request::get(path)
                .body(Body::empty())
                .expect("valid request"),
        )
        .await
        .expect("the router never errors")
}

async fn body(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body fits in a megabyte");
    String::from_utf8(bytes.to_vec()).expect("body is UTF-8")
}

async fn page(path: &str) -> String {
    let response = get(path).await;
    assert_eq!(response.status(), StatusCode::OK, "GET {path}");
    body(response).await
}

/// The link on a board square, with HTML escaping undone.
fn link_for_square(html: &str, square: &str) -> Option<String> {
    let marker = format!(r#"data-sq="{square}""#);
    let before = &html[..html.find(&marker)?];
    let href = before.rsplit("href=\"").next()?.split('"').next()?;
    Some(href.replace("&#38;", "&"))
}

fn header_value(response: &Response, name: header::HeaderName) -> &str {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
}

#[tokio::test]
async fn the_home_page_introduces_braidon_and_shows_contact_links() {
    let response = get("/").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(header_value(&response, header::CONTENT_TYPE).starts_with("text/html"));
    assert!(header_value(&response, header::CONTENT_SECURITY_POLICY).contains("default-src 'none'"));
    assert_eq!(
        header_value(&response, header::X_CONTENT_TYPE_OPTIONS),
        "nosniff"
    );

    let html = body(response).await;
    assert!(
        html.contains("<title>Braidon Whatley · Founding Engineer and Solution Architect</title>")
    );
    assert!(html.contains("Small, careful systems, and the teams that ship them."));
    assert!(html
        .contains(r#"<meta name="description" content="Braidon Whatley is a founding engineer"#));
    assert!(html.contains(r#"<link rel="canonical" href="https://braidonwhatley.com/">"#));
    assert!(html.contains(r#"property="og:title""#));
    assert!(!html.contains("noindex"));

    // Contact details are on the page, with no puzzle in front of them.
    assert!(html.contains(r#"href="mailto:"#));
    assert!(html.contains(r#"href="https://github.com/braidonw""#));
    assert!(html.contains("linkedin.com/in/"));
    assert!(html.contains(r#"href="/play""#));

    for id in ["work", "now", "about", "contact"] {
        assert!(html.contains(&format!(r#"id="{id}""#)), "missing #{id}");
    }
}

#[tokio::test]
async fn the_puzzle_page_starts_on_the_back_rank() {
    let html = page("/play").await;
    assert!(html.contains("The back rank"));
    assert!(html.contains("White to move"));
    assert!(html.contains("Mate in 1"));
    assert!(html.contains("1 move left"));
    assert!(html.contains("Pick a white piece, then its destination."));
    assert_eq!(html.matches(r#"class="sq "#).count(), 64);
    assert!(
        html.contains(r#"<link rel="canonical" href="https://braidonwhatley.com/play/back-rank">"#)
    );
    assert!(!html.contains("noindex"));

    // The rook can be picked up; the black king cannot.
    assert!(html.contains(r#"href="/play/back-rank?sel=a1""#));
    assert!(html.contains(r#"aria-label="a1, white rook""#));
    assert!(html.contains(r#"aria-label="g8, black king""#));
    assert!(!html.contains("sel=g8"));

    // No contact details here, and no hint yet.
    assert!(!html.contains("mailto:"));
    assert!(!html.contains("Hint"));
}

#[tokio::test]
async fn picking_up_a_piece_offers_its_moves() {
    let html = page("/play/back-rank?sel=a1").await;
    assert!(html.contains("is-selected"));
    assert!(html.contains(r#"href="/play/back-rank?line=a1a8""#));
    assert!(html.contains(r#"aria-label="a8, empty, move here""#));
    assert!(html.contains(r#"aria-label="a1, white rook, picked up""#));
    // Clicking the rook again puts it down.
    assert_eq!(
        link_for_square(&html, "a1").as_deref(),
        Some("/play/back-rank")
    );
    assert!(html.contains("noindex"));
}

#[tokio::test]
async fn the_mating_move_solves_the_puzzle() {
    let html = page("/play/back-rank?line=a1a8").await;
    assert!(html.contains("Checkmate."));
    assert!(html.contains("Solved on the first try. Show-off."));
    assert!(html.contains("1. Ra8#"));
    assert!(html.contains("<span>Solved</span>"));
    assert!(!html.contains("Black to move"));
    assert!(html.contains(r#"href="/play/queen-sac-luft""#));
    assert!(html.contains("Play it again"));
    // The finished board takes no more clicks.
    assert!(!html.contains("data-sq="));
}

#[tokio::test]
async fn a_wrong_move_resets_the_board_and_counts_the_try() {
    let html = page("/play/back-rank?line=a1a7").await;
    assert!(html.contains("Not the mating line. The board is reset, so try again."));
    assert_eq!(
        link_for_square(&html, "a1").as_deref(),
        Some("/play/back-rank?sel=a1&tries=1")
    );
    assert!(html.contains(r#"href="/play/back-rank?tries=1" rel="nofollow">Reset</a>"#));
    assert!(!html.contains("Hint"));

    // The second miss brings out the hint.
    let html = page("/play/back-rank?line=a1a7&tries=1").await;
    assert!(html.contains("Hint"));
    assert!(html.contains("back-rank mate"));

    let html = page("/play/back-rank?line=a1a8&tries=2").await;
    assert!(html.contains("Solved after 2 wrong tries."));
}

#[tokio::test]
async fn a_two_move_puzzle_plays_the_defenders_reply() {
    let html = page("/play/king-and-queen").await;
    assert!(html.contains("2 moves left"));

    // A quiet first move: the defender answers and one move remains.
    let html = page("/play/king-and-queen?line=f1f5").await;
    assert!(html.contains("1. Qf5 K"));
    assert!(html.contains("1 move left"));
    assert!(html.contains("White to move"));

    // The next links carry the line so far.
    assert_eq!(
        link_for_square(&html, "f5").as_deref(),
        Some("/play/king-and-queen?line=f1f5&sel=f5")
    );
}

#[tokio::test]
async fn a_tampered_line_goes_back_to_a_fresh_board() {
    for path in [
        "/play/back-rank?line=e2e4",
        "/play/back-rank?line=a1a8,a8a1",
        "/play/back-rank?line=%22%3E%3Cscript%3E",
    ] {
        let response = get(path).await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER, "GET {path}");
        assert_eq!(header_value(&response, header::LOCATION), "/play/back-rank");
    }

    let response = get("/play/back-rank?line=e2e4&tries=3").await;
    assert_eq!(
        header_value(&response, header::LOCATION),
        "/play/back-rank?tries=3"
    );
}

#[tokio::test]
async fn odd_query_values_are_ignored_not_errors() {
    let html = page("/play/back-rank?sel=zz&tries=lots").await;
    assert!(!html.contains("is-selected"));
    assert!(!html.contains("Hint"));

    let html = page("/play/back-rank?sel=g8").await;
    assert!(!html.contains("is-selected"));

    let html = page("/play/back-rank?tries=100000").await;
    assert!(html.contains("tries=99"));
}

#[tokio::test]
async fn every_puzzle_has_a_page() {
    for puzzle in &braidonwhatley::puzzle::PUZZLES {
        let html = page(&format!("/play/{}", puzzle.id)).await;
        assert!(html.contains(&format!("Mate in {}", puzzle.mate_in)));
    }
}

#[tokio::test]
async fn unknown_pages_and_puzzles_are_404s() {
    for path in ["/nope", "/play/nope", "/assets/nope.css"] {
        let response = get(path).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "GET {path}");
        let html = body(response).await;
        assert!(html.contains("That page isn't here."));
        assert!(html.contains("noindex"));
    }
}

#[tokio::test]
async fn assets_are_served_with_types_and_long_caching() {
    let html = page("/play").await;
    for (prefix, content_type) in [
        ("/assets/site.css?v=", "text/css"),
        ("/assets/play.js?v=", "text/javascript"),
    ] {
        let href = html
            .split('"')
            .find(|part| part.starts_with(prefix))
            .unwrap_or_else(|| panic!("no link to {prefix}"));
        let response = get(href).await;
        assert_eq!(response.status(), StatusCode::OK, "GET {href}");
        assert!(header_value(&response, header::CONTENT_TYPE).starts_with(content_type));
        assert!(header_value(&response, header::CACHE_CONTROL).contains("immutable"));
        assert!(!body(response).await.is_empty());
    }

    // The home page has no script to load.
    assert!(!page("/").await.contains("/assets/play.js"));
}

#[tokio::test]
async fn the_small_files_are_served() {
    let response = get("/healthz").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body(response).await, "ok");

    let response = get("/robots.txt").await;
    assert!(header_value(&response, header::CONTENT_TYPE).starts_with("text/plain"));
    assert!(body(response).await.contains("User-agent: *"));

    let response = get("/favicon.ico").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(header_value(&response, header::CONTENT_TYPE), "image/png");
}
