use crate::environment::render;
use crate::http::story;
use axum::http::StatusCode;
use pulldown_cmark::{Parser, html};
use serde_json::Value;

pub async fn home(current_path: &str) -> Result<String, StatusCode> {
    let content = story(&["home"]).await?;
    let sections: Vec<String> = text_contents(&content)
        .into_iter()
        .map(markdown_to_html)
        .collect();
    render("home.html", current_path, sections)
}

pub async fn home_md_content() -> Result<String, StatusCode> {
    Ok(text_contents(&story(&["home"]).await?).join("\n\n"))
}

fn text_contents(value: &Value) -> Vec<&str> {
    let mut texts = Vec::new();
    collect_text_contents(value, &mut texts);
    texts
}

fn collect_text_contents<'a>(value: &'a Value, texts: &mut Vec<&'a str>) {
    match value {
        Value::Object(o) if o.get("component").is_some_and(|c| c == "TextContent") => {
            let hidden = o.get("hidden").and_then(Value::as_bool).unwrap_or(false);
            texts.extend(
                o.get("text")
                    .and_then(Value::as_str)
                    .filter(|text| !hidden && !text.is_empty()),
            );
        }
        Value::Object(o) => o.values().for_each(|v| collect_text_contents(v, texts)),
        Value::Array(a) => a.iter().for_each(|v| collect_text_contents(v, texts)),
        _ => {}
    }
}

fn markdown_to_html(markdown: &str) -> String {
    let mut output = String::new();
    html::push_html(&mut output, Parser::new(markdown));
    output
}
