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

    // Contact details are on the page.
    assert!(html.contains(r#"href="mailto:"#));
    assert!(html.contains(r#"href="https://github.com/braidonw""#));
    assert!(html.contains("linkedin.com/in/"));

    for id in ["work", "now", "about", "contact"] {
        assert!(html.contains(&format!(r#"id="{id}""#)), "missing #{id}");
    }
}

#[tokio::test]
async fn unknown_pages_are_404s() {
    for path in ["/nope", "/play", "/assets/nope.css"] {
        let response = get(path).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "GET {path}");
        let html = body(response).await;
        assert!(html.contains("That page isn't here."));
        assert!(html.contains("noindex"));
    }
}

#[tokio::test]
async fn assets_are_served_with_types_and_long_caching() {
    let html = page("/").await;
    let href = html
        .split('"')
        .find(|part| part.starts_with("/assets/site.css?v="))
        .expect("no link to the stylesheet");
    let response = get(href).await;
    assert_eq!(response.status(), StatusCode::OK, "GET {href}");
    assert!(header_value(&response, header::CONTENT_TYPE).starts_with("text/css"));
    assert!(header_value(&response, header::CACHE_CONTROL).contains("immutable"));
    assert!(!body(response).await.is_empty());

    assert!(!html.contains("<script"));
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
