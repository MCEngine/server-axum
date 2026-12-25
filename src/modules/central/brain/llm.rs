//! The OpenAI-compatible API the brain thinks and embeds through, OpenRouter by default.

use std::sync::LazyLock;
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, ClientBuilder};
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::util::net::public_only;

const TIMEOUT: Duration = Duration::from_secs(120);
/// The most of an answer that is kept in memory.
const MAX_ANSWER_BYTES: usize = 8 * 1024 * 1024;
/// The most calls of one round. Each one costs a search, and the API decides how many it asks for.
const MAX_TOOL_CALLS: usize = 4;

/// Refuses every redirect, so the key of the caller only goes to the host that was checked.
fn builder() -> ClientBuilder {
    let refuse = Policy::custom(|attempt| attempt.error("a redirect was refused"));
    reqwest::Client::builder().timeout(TIMEOUT).redirect(refuse)
}

/// For the configured API, which may be a private host.
static CONFIGURED: LazyLock<reqwest::Result<Client>> = LazyLock::new(|| builder().build());
/// For an API a caller named.
static NAMED: LazyLock<reqwest::Result<Client>> = LazyLock::new(|| public_only(builder()).build());

/// Where to send a call, and who pays for it.
pub struct Api {
    pub url: String,
    /// Whether a caller named it, so it has to be on the public internet.
    pub named: bool,
    pub token: String,
}

/// What the model may use to answer.
pub enum Help {
    Nothing,
    /// A list of tool definitions.
    Tools(Value),
    WebSearch,
}

pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// The JSON the model wrote, unparsed.
    pub arguments: String,
}

pub struct Citation {
    pub url: String,
    pub title: String,
}

pub struct ChatResult {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    /// Web pages the answer drew on, after a web search.
    pub citations: Vec<Citation>,
    pub total_tokens: i64,
}

pub async fn chat(api: &Api, model: &str, messages: &[Value], help: Help) -> Result<ChatResult> {
    let mut body = json!({ "model": model, "messages": messages });
    match help {
        Help::Nothing => {}
        Help::Tools(tools) => body["tools"] = tools,
        Help::WebSearch => body["plugins"] = json!([{ "id": "web", "max_results": 5 }]),
    }
    let answer = post(api, "/chat/completions", &body).await?;
    let message = &answer["choices"][0]["message"];
    Ok(ChatResult {
        content: message["content"].as_str().unwrap_or_default().to_owned(),
        tool_calls: tool_calls(&message["tool_calls"]),
        citations: list(&message["annotations"]).filter_map(citation).collect(),
        total_tokens: answer["usage"]["total_tokens"].as_i64().unwrap_or_default(),
    })
}

/// The vector of a text.
pub async fn embed(api: &Api, model: &str, input: &str) -> Result<Vec<f64>> {
    let mut answer = post(api, "/embeddings", &json!({ "model": model, "input": input })).await?;
    serde_json::from_value(answer["data"][0]["embedding"].take())
        .map_err(|_| failed("The AI API returned no embedding."))
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn tool_calls(calls: &Value) -> Vec<ToolCall> {
    list(calls)
        .filter_map(|call| Some((call, call["function"]["name"].as_str()?)))
        .take(MAX_TOOL_CALLS)
        .enumerate()
        .map(|(index, (call, name))| ToolCall {
            id: call["id"].as_str().map_or_else(|| format!("call_{index}"), str::to_owned),
            name: name.to_owned(),
            arguments: call["function"]["arguments"].as_str().unwrap_or("{}").to_owned(),
        })
        .collect()
}

fn citation(annotation: &Value) -> Option<Citation> {
    let cited = &annotation["url_citation"];
    let url = cited["url"].as_str()?;
    Some(Citation { url: url.to_owned(), title: cited["title"].as_str().unwrap_or(url).to_owned() })
}

async fn post(api: &Api, path: &str, body: &Value) -> Result<Value> {
    let unreachable = |error: &reqwest::Error| failed(format!("The AI API could not be reached: {error}"));
    let client = if api.named { &*NAMED } else { &*CONFIGURED }.as_ref().map_err(unreachable)?;
    let mut response = client
        .post(format!("{}{path}", api.url.trim_end_matches('/')))
        .bearer_auth(&api.token)
        .header("http-referer", "https://github.com/MCEngine")
        .header("x-title", "MCEngine Central")
        .json(body)
        .send()
        .await
        .map_err(|error| unreachable(&error.without_url()))?;
    let status = response.status();
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| unreachable(&error.without_url()))? {
        if bytes.len() + chunk.len() > MAX_ANSWER_BYTES {
            return Err(failed("The answer of the AI API is too large."));
        }
        bytes.extend_from_slice(&chunk);
    }
    // Bytes that are no JSON read as nothing, and the status decides.
    let answer: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    if !status.is_success() {
        let reason = answer["error"]["message"].as_str().map_or(format!("HTTP {}", status.as_u16()), str::to_owned);
        return Err(failed(format!("The AI API refused the request: {reason}")));
    }
    Ok(answer)
}

/// The message is safe to show the caller.
fn failed(message: impl Into<String>) -> Error {
    Error::bad_gateway("ai_api_failed", message)
}
