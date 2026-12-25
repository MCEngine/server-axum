//! The loop in which the brain thinks, and the pages it learns from.

use std::collections::HashSet;

use axum::extract::FromRef;
use serde::Serialize;
use serde_json::{Value, json};

use super::llm::{self, Api, ChatResult, Help};
use super::repository::{self, NewPage, Page};
use super::tools::{self, Source};
use crate::error::{Error, Result};
use crate::state::AppState;
use crate::util::net::{UnsafeUrl, assert_fetchable};

const SYSTEM_PROMPT: &str = "You are the central brain of a Minecraft server network. Another AI agent, running on \
    one game server, has handed you a question it cannot answer from that server alone. \
    Use search_knowledge for anything about this network: its rules, guides and lore, and what has happened \
    on any of its servers. Use web_search for anything about the outside world, Minecraft itself, or plugins. \
    Call tools only when they help. Answer in plain text, concisely, and say when you found nothing.";

#[derive(Clone)]
pub struct BrainService {
    app: AppState,
}

impl FromRef<AppState> for BrainService {
    fn from_ref(app: &AppState) -> Self {
        Self { app: app.clone() }
    }
}

pub struct Question {
    pub question: String,
    pub token: String,
    pub model: Option<String>,
    pub api_url: Option<String>,
    /// Whether the log of MCLog, with the chat and the commands of players, is searched too.
    pub include_logs: bool,
}

#[derive(Serialize)]
pub struct Answer {
    answer: String,
    sources: Vec<Source>,
    model: String,
    steps: u32,
    total_tokens: i64,
}

impl BrainService {
    pub async fn ask(&self, asked: Question) -> Result<Answer> {
        let config = &self.app.config;
        let api = self.api(asked.api_url, asked.token).await?;
        let model = asked.model.unwrap_or_else(|| config.central_agent_model.clone());
        let mut messages = vec![
            json!({ "role": "system", "content": SYSTEM_PROMPT }),
            json!({ "role": "user", "content": asked.question }),
        ];
        let mut sources = Vec::new();
        let mut total_tokens = 0;
        let mut steps = 1;
        loop {
            // The last round offers no tools, so the loop always ends in an answer.
            let is_last = steps >= config.central_agent_max_steps;
            let help = if is_last { Help::Nothing } else { Help::Tools(tools::definitions(asked.include_logs)) };
            let result = llm::chat(&api, &model, &messages, help).await?;
            total_tokens += result.total_tokens;
            if is_last || result.tool_calls.is_empty() {
                let sources = without_repeats(sources);
                return Ok(Answer { answer: result.content, sources, model, steps, total_tokens });
            }
            messages.push(as_message(&result));
            for call in &result.tool_calls {
                let findings = tools::run(&self.app, &api, &model, call, asked.include_logs).await?;
                total_tokens += findings.tokens;
                sources.extend(findings.sources);
                messages.push(json!({ "role": "tool", "tool_call_id": call.id, "content": findings.text }));
            }
            steps += 1;
        }
    }

    pub async fn add_page(&self, new: NewPage, token: String, api_url: Option<String>) -> Result<Page> {
        let api = self.api(api_url, token).await?;
        let model = &self.app.config.central_embedding_model;
        let vector = llm::embed(&api, model, &format!("{}\n\n{}", new.title, new.content)).await?;
        Ok(repository::add(&self.app.db, new, model, &vector, self.app.now()).await?)
    }

    /// The API to call. A caller may name its own, since the key it sends belongs there,
    /// but this server does not fetch wherever it is told: any other than the configured
    /// one is checked first.
    async fn api(&self, requested: Option<String>, token: String) -> Result<Api> {
        let configured = self.app.config.central_openrouter_url.trim_end_matches('/');
        match requested {
            Some(url) if url.trim_end_matches('/') != configured => {
                let url = assert_fetchable(&url, &*self.app.internet).await;
                let url = url.map_err(|UnsafeUrl(reason)| Error::bad_request("unsafe_api_url", reason))?;
                Ok(Api { url: url.into(), named: true, token })
            }
            _ => Ok(Api { url: configured.to_owned(), named: false, token }),
        }
    }
}

/// What the model said, as the next call has to repeat it.
fn as_message(result: &ChatResult) -> Value {
    let call = |call: &llm::ToolCall| {
        let function = json!({ "name": call.name, "arguments": call.arguments });
        json!({ "id": call.id, "type": "function", "function": function })
    };
    json!({
        "role": "assistant",
        "content": Some(&result.content).filter(|content| !content.is_empty()),
        "tool_calls": result.tool_calls.iter().map(call).collect::<Vec<_>>(),
    })
}

fn without_repeats(mut sources: Vec<Source>) -> Vec<Source> {
    let mut seen = HashSet::new();
    sources.retain(|source| seen.insert(source.reference.clone()));
    sources
}
