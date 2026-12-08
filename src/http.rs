use crate::pages::fallback::fallback;
use axum::http::header::{ACCEPT, CONTENT_TYPE, VARY};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use reqwest::Url;
use serde_json::Value;
use std::env;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tracing::warn;

const STORIES_PER_PAGE: usize = 100;
const CV_MAX_AGE: Duration = Duration::from_secs(10);

static CV: Mutex<Option<(u64, Instant)>> = Mutex::new(None);

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .pool_max_idle_per_host(10)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .build()
        .expect("Failed to build HTTP client")
});

static ST_TOKEN: LazyLock<String> =
    LazyLock::new(|| env::var("ST_TOKEN").expect("ST_TOKEN not set"));
static ST_BASE_URL: LazyLock<Url> = LazyLock::new(|| env_url("ST_BASE_URL"));
static AP_DATA: LazyLock<Url> = LazyLock::new(|| env_url("AP_DATA"));
pub static AP_BASE_URL: LazyLock<Url> = LazyLock::new(|| join(&env_url("AP_BASE_URL"), &[""]));

pub fn load_config() {
    LazyLock::force(&ST_TOKEN);
    LazyLock::force(&ST_BASE_URL);
    LazyLock::force(&AP_DATA);
    LazyLock::force(&AP_BASE_URL);
}

fn env_url(key: &str) -> Url {
    env::var(key)
        .unwrap_or_else(|_| panic!("{key} not set"))
        .parse()
        .ok()
        .filter(|url: &Url| !url.cannot_be_a_base())
        .unwrap_or_else(|| panic!("{key} is not a valid URL"))
}

fn join(base: &Url, path: &[&str]) -> Url {
    let mut url = base.clone();
    url.path_segments_mut()
        .expect("Base URL cannot have path segments")
        .pop_if_empty()
        .extend(path);
    url
}

fn upstream_error(error: reqwest::Error) -> StatusCode {
    if error.status() == Some(StatusCode::NOT_FOUND) {
        return StatusCode::NOT_FOUND;
    }
    let path = error.url().map(|url| url.path().to_owned());
    warn!(path, error = %error.without_url(), "Upstream request failed");
    StatusCode::BAD_GATEWAY
}

async fn fetch(url: Url) -> Result<reqwest::Response, StatusCode> {
    CLIENT
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(upstream_error)
}

fn fresh_cv(latest: Option<(u64, Instant)>) -> Option<u64> {
    latest
        .filter(|(_, sent_at)| sent_at.elapsed() < CV_MAX_AGE)
        .map(|(cv, _)| cv)
}

fn unexpected_reply(field: &str) -> StatusCode {
    warn!(field, "Unexpected Storyblok reply");
    StatusCode::BAD_GATEWAY
}

async fn storyblok(
    path: &[&str],
    query: &[(&str, &str)],
    field: &str,
    pinned_cv: Option<u64>,
) -> Result<(Value, Option<u64>), StatusCode> {
    let sent_at = Instant::now();
    let sent_cv = pinned_cv.or_else(|| fresh_cv(*CV.lock().unwrap()));
    let mut url = join(&ST_BASE_URL, path);
    url.query_pairs_mut()
        .extend_pairs(query)
        .extend_pairs(sent_cv.map(|cv| ("cv", cv.to_string())))
        .append_pair("token", &ST_TOKEN);
    let mut body = fetch(url)
        .await?
        .json::<Value>()
        .await
        .map_err(upstream_error)?;
    let cv = body["cv"].as_u64();
    if let Some(cv) = cv {
        let mut latest = CV.lock().unwrap();
        if latest.is_none_or(|(known, _)| cv > known || (cv == known && sent_cv.is_none())) {
            *latest = Some((cv, sent_at));
        }
    }
    let value = body
        .get_mut(field)
        .map(Value::take)
        .ok_or_else(|| unexpected_reply(field))?;
    Ok((value, cv))
}

pub async fn story(path: &[&str]) -> Result<Value, StatusCode> {
    if path.iter().any(|segment| {
        matches!(*segment, "" | "." | "..")
            || segment.contains(|c: char| matches!(c, '/' | '\\') || c.is_control())
    }) {
        return Err(StatusCode::NOT_FOUND);
    }
    storyblok(path, &[], "story", None)
        .await
        .map(|(story, _)| story)
}

pub async fn stories(prefix: &str) -> Result<Vec<Value>, StatusCode> {
    let per_page = STORIES_PER_PAGE.to_string();
    let mut stories = Vec::new();
    let mut cv = None;
    for page in 1_u32.. {
        let page = page.to_string();
        let query = [
            ("starts_with", prefix),
            ("excluding_fields", "long_text"),
            ("per_page", &per_page),
            ("page", &page),
        ];
        let (batch, page_cv) = storyblok(&[], &query, "stories", cv).await?;
        let Value::Array(batch) = batch else {
            return Err(unexpected_reply("stories"));
        };
        cv = cv.or(page_cv);
        let is_last_page = batch.len() < STORIES_PER_PAGE;
        stories.extend(batch);
        if is_last_page {
            break;
        }
    }
    Ok(stories)
}

pub fn jstr<'a>(v: &'a Value, ptr: &str) -> &'a str {
    v.pointer(ptr).and_then(Value::as_str).unwrap_or("")
}

pub fn md(body: String) -> Response {
    (
        [
            (CONTENT_TYPE, "text/markdown; charset=utf-8"),
            (VARY, "Accept"),
        ],
        body,
    )
        .into_response()
}

pub fn html(body: String) -> Response {
    ([(VARY, "Accept")], Html(body)).into_response()
}

pub async fn not_found() -> Result<Response, StatusCode> {
    Ok((StatusCode::NOT_FOUND, html(fallback()?)).into_response())
}

pub fn wants_markdown(headers: &HeaderMap) -> bool {
    let accept = headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let markdown = quality(accept, &["text/markdown"]);
    markdown > 0.0 && markdown >= quality(accept, &["text/html", "text/*", "*/*"])
}

fn quality(accept: &str, ranges: &[&str]) -> f32 {
    ranges
        .iter()
        .find_map(|range| {
            accept.split(',').find_map(|item| {
                let mut params = item.split(';').map(str::trim);
                if !params.next()?.eq_ignore_ascii_case(range) {
                    return None;
                }
                params
                    .find_map(|param| {
                        param
                            .strip_prefix("q=")
                            .or_else(|| param.strip_prefix("Q="))
                    })
                    .map_or(Some(1.0), |q| q.parse().ok())
            })
        })
        .unwrap_or(0.0)
}

pub async fn xml_content(path: &str) -> Result<String, StatusCode> {
    fetch(join(&AP_DATA, &[path.trim_start_matches('/')]))
        .await?
        .text()
        .await
        .map_err(upstream_error)
}
