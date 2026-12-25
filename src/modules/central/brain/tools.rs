//! The two tools of the brain: a search of what the network knows, and of the web.

use serde::Serialize;
use serde_json::{Value, json};

use super::llm::{self, Api, Help, ToolCall};
use super::repository;
use crate::error::Result;
use crate::modules::central::mclog;
use crate::state::AppState;
use crate::util::js;
use crate::util::vectors::top_k;

/// Where an answer came from.
#[derive(Serialize)]
pub struct Source {
    #[serde(rename = "type")]
    kind: &'static str,
    title: String,
    /// A URL for the web, else `knowledge:<id>` or `log:<id>`.
    #[serde(rename = "ref")]
    pub reference: String,
}

/// What a tool answers the model.
#[derive(Default)]
pub struct Findings {
    pub text: String,
    pub sources: Vec<Source>,
    pub tokens: i64,
}

impl Findings {
    fn nothing(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Self::default() }
    }
}

pub fn definitions(include_logs: bool) -> Value {
    let log = if include_logs { " and the log of what happened on every server" } else { "" };
    json!([
        {
            "type": "function",
            "function": {
                "name": "search_knowledge",
                "description": format!(
                    "Search the network's knowledge pages{log}, by meaning. Returns the closest matches."
                ),
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "What to look for, in plain words." },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 10,
                            "description": "How many matches to return. Default 5.",
                        },
                    },
                    "required": ["query"],
                },
            },
        },
        {
            "type": "function",
            "function": {
                "name": "web_search",
                "description": "Search the web and get a summary with sources.",
                "parameters": {
                    "type": "object",
                    "properties": { "query": { "type": "string", "description": "The search query." } },
                    "required": ["query"],
                },
            },
        },
    ])
}

/// Runs what the model asked for. A mistake of the model is an answer to it, not an error.
pub async fn run(app: &AppState, api: &Api, model: &str, call: &ToolCall, include_logs: bool) -> Result<Findings> {
    let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or_default();
    let query = js::trim(arguments["query"].as_str().unwrap_or_default());
    if query.is_empty() {
        return Ok(Findings::nothing("The tool needs a non-empty \"query\"."));
    }
    match call.name.as_str() {
        "search_knowledge" => {
            let limit = arguments["limit"].as_f64().map_or(5, |limit| limit.clamp(1.0, 10.0) as usize);
            search_knowledge(app, api, query, limit, include_logs).await
        }
        "web_search" => web_search(api, model, query).await,
        name => Ok(Findings::nothing(format!("There is no tool named {name}."))),
    }
}

/// Ranks the knowledge pages, and with `include_logs` the log of the network, by their closeness to a query.
async fn search_knowledge(
    app: &AppState,
    api: &Api,
    query: &str,
    limit: usize,
    include_logs: bool,
) -> Result<Findings> {
    let model = &app.config.central_embedding_model;
    let vector = llm::embed(api, model, query).await?;
    let pages = repository::search(&app.db, model, &vector, limit).await?;
    let entries = if include_logs { mclog::search(&app.db, model, &vector, limit).await? } else { Vec::new() };

    let pages = pages.into_iter().map(|(page, similarity)| {
        let reference = format!("knowledge:{}", page.id);
        let text = format!("[{reference}] {}\n{}", page.title, clip(&page.content, 2000));
        (similarity, Source { kind: "knowledge", title: page.title, reference }, text)
    });
    let entries = entries.into_iter().map(|(entry, similarity)| {
        let reference = format!("log:{}", entry.id);
        let text = format!("[{reference} at {}] {}", entry.created_at, clip(&entry.contents, 1000));
        (similarity, Source { kind: "log", title: clip(&entry.contents, 80), reference }, text)
    });
    let related = pages.chain(entries).filter(|(similarity, ..)| *similarity > 0.0);
    let closest = top_k(related, |(similarity, ..)| *similarity, limit);
    if closest.is_empty() {
        return Ok(Findings::nothing("Nothing that may be searched matches."));
    }
    let (sources, texts): (_, Vec<_>) = closest.into_iter().map(|((_, source, text), _)| (source, text)).unzip();
    Ok(Findings { text: texts.join("\n\n"), sources, tokens: 0 })
}

/// Asks the model again with the web plugin of OpenRouter on.
async fn web_search(api: &Api, model: &str, query: &str) -> Result<Findings> {
    let question = [json!({ "role": "user", "content": query })];
    let result = llm::chat(api, model, &question, Help::WebSearch).await?;
    let mut text = result.content;
    if !result.citations.is_empty() {
        let cited: Vec<_> = result.citations.iter().map(|page| format!("- {}: {}", page.title, page.url)).collect();
        text = format!("{text}\n\nSources:\n{}", cited.join("\n"));
    }
    let source = |page: llm::Citation| Source { kind: "web", title: page.title, reference: page.url };
    Ok(Findings { text, sources: result.citations.into_iter().map(source).collect(), tokens: result.total_tokens })
}

/// The first `max` UTF-16 units of a text, with a mark when there was more.
fn clip(text: &str, max: usize) -> String {
    if js::length(text) <= max {
        return text.to_owned();
    }
    let mut length = 0;
    let fits = |character: &char| {
        length += character.len_utf16();
        length <= max
    };
    text.chars().take_while(fits).chain(['…']).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_by_utf16_units() {
        assert_eq!(clip("abc", 3), "abc");
        assert_eq!(clip("abcd", 3), "abc…");
        assert_eq!(clip("a\u{1F600}b", 2), "a…");
    }
}
