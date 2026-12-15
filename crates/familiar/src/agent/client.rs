use super::schema::{SYSTEM_PROMPT, action_schema};
use crate::config::AgentConfig;
use familiar_core::Action;
use serde_json::{Value, json};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AgentError {
    #[error("environment variable {0} with the API key is missing")]
    MissingApiKey(String),
    #[error("environment variable {0} is empty")]
    EmptyApiKey(String),
    #[error("agent base_url is empty")]
    EmptyBaseUrl,
    #[error("agent transport error: {0}")]
    Transport(String),
    #[error("invalid JSON response: {0}")]
    Json(#[from] serde_json::Error),
    #[error("agent did not propose an action: {0}")]
    NoAction(String),
    #[error("invalid action returned by the model: {0}")]
    InvalidAction(String),
}

pub struct AgentClient {
    endpoint: String,
    model: String,
    api_key: String,
}

impl AgentClient {
    pub fn from_config(config: &AgentConfig) -> Result<Self, AgentError> {
        let raw = std::env::var_os(&config.api_key_env)
            .ok_or_else(|| AgentError::MissingApiKey(config.api_key_env.clone()))?;
        let api_key = raw
            .to_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| AgentError::EmptyApiKey(config.api_key_env.clone()))?
            .to_owned();
        Self::with_api_key(config, api_key)
    }

    pub fn with_api_key(config: &AgentConfig, api_key: String) -> Result<Self, AgentError> {
        let base_url = config.base_url.trim().trim_end_matches('/');
        if base_url.is_empty() {
            return Err(AgentError::EmptyBaseUrl);
        }
        Ok(Self {
            endpoint: format!("{base_url}/chat/completions"),
            model: config.model.trim().to_owned(),
            api_key,
        })
    }

    pub fn propose(&self, transcript: &str) -> Result<Action, AgentError> {
        let body = self.request_body(transcript);
        let mut response = ureq::post(&self.endpoint)
            .header("authorization", &format!("Bearer {}", self.api_key))
            .header("content-type", "application/json")
            .send_json(&body)
            .map_err(|error| AgentError::Transport(error.to_string()))?;
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|error| AgentError::Transport(error.to_string()))?;
        parse_response(&text)
    }

    fn request_body(&self, transcript: &str) -> Value {
        json!({
            "model": self.model,
            "temperature": 0,
            "messages": [
                { "role": "system", "content": SYSTEM_PROMPT },
                { "role": "user", "content": transcript }
            ],
            "tools": [{
                "type": "function",
                "function": {
                    "name": "propose_action",
                    "description": "Propose a single atomic desktop action",
                    "parameters": action_schema()
                }
            }]
        })
    }
}

fn parse_response(body: &str) -> Result<Action, AgentError> {
    let root: Value = serde_json::from_str(body)?;
    let message = root
        .pointer("/choices/0/message")
        .ok_or_else(|| AgentError::NoAction("falta choices[0].message".to_owned()))?;
    if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
        for call in calls {
            let name = call.pointer("/function/name").and_then(Value::as_str);
            if name == Some("propose_action") {
                let arguments = call
                    .pointer("/function/arguments")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        AgentError::NoAction("the tool call did not include arguments".to_owned())
                    })?;
                return parse_action(arguments);
            }
        }
    }
    if let Some(content) = message.get("content").and_then(Value::as_str) {
        return parse_action(content);
    }
    Err(AgentError::NoAction(
        "response has neither tool_calls nor content".to_owned(),
    ))
}

fn parse_action(raw: &str) -> Result<Action, AgentError> {
    let trimmed = raw.trim();
    let json_text = match (trimmed.find('{'), trimmed.rfind('}')) {
        (Some(start), Some(end)) if start <= end => &trimmed[start..=end],
        _ => trimmed,
    };
    serde_json::from_str(json_text)
        .map_err(|error| AgentError::InvalidAction(format!("{error}: {json_text}")))
}
