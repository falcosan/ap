use crate::environment::SITE_NAME;
use crate::http::AP_BASE_URL;
use crate::pages::blog::{article_links, blog_articles};
use axum::http::StatusCode;

pub async fn llms_content() -> Result<String, StatusCode> {
    Ok(format!(
        "# {SITE_NAME}\n\n## Pages\n\n- [Home]({}.md)\n\n## Blog\n\n{}",
        AP_BASE_URL.as_str(),
        article_links(&blog_articles().await?)
    ))
}
