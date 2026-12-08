pub mod article;

use crate::environment::render;
use crate::http::{AP_BASE_URL, jstr, stories};
use axum::http::StatusCode;
use serde_json::Value;
use std::fmt::Write;

pub async fn blog(current_path: &str) -> Result<String, StatusCode> {
    render("blog.html", current_path, blog_articles().await?)
}

pub async fn blog_md_content() -> Result<String, StatusCode> {
    Ok(format!(
        "# Blog\n\n{}",
        article_links(&blog_articles().await?)
    ))
}

pub async fn blog_articles() -> Result<Vec<Value>, StatusCode> {
    let mut articles = stories("blog/").await?;
    articles.retain(|a| {
        jstr(a, "/full_slug")
            .strip_prefix("blog/")
            .is_some_and(|slug| !slug.is_empty() && !slug.contains('/'))
            && !jstr(a, "/content/title").is_empty()
    });
    Ok(articles)
}

pub fn article_links(articles: &[Value]) -> String {
    let base = AP_BASE_URL.as_str();
    articles.iter().fold(String::new(), |mut links, a| {
        let title = jstr(a, "/content/title")
            .replace('\\', "\\\\")
            .replace('[', "\\[")
            .replace(']', "\\]");
        let _ = writeln!(links, "- [{title}]({base}{}.md)", jstr(a, "/full_slug"));
        links
    })
}
