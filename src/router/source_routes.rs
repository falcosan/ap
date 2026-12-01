use axum::{
    Router,
    http::{HeaderValue, header::CACHE_CONTROL},
};
use tower_http::{services::ServeFile, set_header::SetResponseHeaderLayer};

pub fn source_routes() -> Router {
    Router::new()
        .route_service("/index.css", ServeFile::new("src/static/index.css"))
        .route_service("/robots.txt", ServeFile::new("src/static/robots.txt"))
        .route_service("/favicon.ico", ServeFile::new("src/static/favicon.ico"))
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-cache"),
        ))
}
