use crate::environment::render;
use crate::http::{jstr, story};
use axum::http::StatusCode;
use tracing::error;

pub async fn article(current_path: &str, slug: &str) -> Result<String, StatusCode> {
    render("article.html", current_path, story(&["blog", slug]).await?)
}

pub async fn article_md_content(slug: &str) -> Result<String, StatusCode> {
    let article = story(&["blog", slug]).await?;
    let body = htmd::convert(jstr(&article, "/content/long_text")).map_err(|error| {
        error!(%error, slug, "Failed to convert article to Markdown");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let intro = jstr(&article, "/content/intro");
    let subtitle = if intro.is_empty() {
        String::new()
    } else {
        format!("## {intro}\n\n")
    };
    Ok(format!(
        "# {}\n\n{subtitle}{body}",
        jstr(&article, "/content/title")
    ))
}
