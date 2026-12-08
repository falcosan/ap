use crate::http::{html, md, not_found, wants_markdown, xml_content};
use crate::pages::{
    blog::{
        article::{article, article_md_content},
        blog, blog_md_content,
    },
    home::{home, home_md_content},
    llms::llms_content,
};
use axum::{
    Router,
    extract::Path,
    http::{HeaderMap, StatusCode, Uri, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
    routing::get,
};

async fn llms_handler() -> Result<Response, StatusCode> {
    Ok(md(llms_content().await?))
}

async fn html_page(page: Result<String, StatusCode>) -> Result<Response, StatusCode> {
    match page {
        Err(StatusCode::NOT_FOUND) => not_found().await,
        page => Ok(html(page?)),
    }
}

async fn home_handler(uri: Uri, headers: HeaderMap) -> Result<Response, StatusCode> {
    if wants_markdown(&headers) {
        return home_md().await;
    }
    html_page(home(uri.path()).await).await
}

async fn blog_handler(uri: Uri, headers: HeaderMap) -> Result<Response, StatusCode> {
    if wants_markdown(&headers) {
        return blog_md().await;
    }
    html_page(blog(uri.path()).await).await
}

async fn xml_handler(uri: Uri) -> Result<Response, StatusCode> {
    let body = xml_content(uri.path()).await?;
    Ok(([(CONTENT_TYPE, "application/xml")], body).into_response())
}

async fn home_md() -> Result<Response, StatusCode> {
    Ok(md(home_md_content().await?))
}

async fn blog_md() -> Result<Response, StatusCode> {
    Ok(md(blog_md_content().await?))
}

async fn article_handler(
    uri: Uri,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (bare, as_md) = slug
        .strip_suffix(".md")
        .map_or_else(|| (slug.as_str(), wants_markdown(&headers)), |s| (s, true));
    if as_md {
        return Ok(md(article_md_content(bare).await?));
    }
    html_page(article(uri.path(), &slug).await).await
}

pub fn page_routes() -> Router {
    Router::new()
        .route("/", get(home_handler))
        .route("/.md", get(home_md))
        .route("/blog", get(blog_handler))
        .route("/blog.md", get(blog_md))
        .route("/blog/{slug}", get(article_handler))
        .route("/rss.xml", get(xml_handler))
        .route("/llms.txt", get(llms_handler))
        .route("/sitemap.xml", get(xml_handler))
}
