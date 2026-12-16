//! Routes, handlers and view models.

use std::sync::{Arc, LazyLock};

use askama::Template;
use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};

const SITE_CSS: &str = include_str!("../static/site.css");
const ROBOTS_TXT: &str = include_str!("../static/robots.txt");
const FAVICON: &[u8] = include_bytes!("../static/favicon.ico");

/// Asset URLs carry a content hash, so they can be cached forever and still
/// change the moment the file does.
static CSS_HREF: LazyLock<String> =
    LazyLock::new(|| format!("/assets/site.css?v={:016x}", fnv1a(SITE_CSS.as_bytes())));

const HOME_DESCRIPTION: &str = "Braidon Whatley is a founding engineer at SuperAPI in Melbourne \
    and a 2026 ASFA Future Leader, building the systems that connect payroll software, super \
    funds and the ATO.";

const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; \
    style-src 'self' https://fonts.googleapis.com; \
    font-src https://fonts.gstatic.com; \
    img-src 'self'; \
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
        .route("/healthz", get(|| async { "ok" }))
        .route("/assets/site.css", get(site_css))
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
    let template = NotFoundTemplate {
        page: Page {
            title: "Page not found · Braidon Whatley".to_string(),
            description: HOME_DESCRIPTION,
            canonical: format!("{}/", config.site_url),
            noindex: true,
            css: &CSS_HREF,
        },
    };
    render(StatusCode::NOT_FOUND, &template)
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
    fn the_hash_changes_with_the_content() {
        assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
    }
}
