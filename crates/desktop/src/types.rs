use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DesktopError {
    #[error("action rejected by authorization: {0}")]
    Unauthorized(String),
    #[error("action does not match the approval token")]
    ActionMismatch,
    #[error("turn does not match the approval token")]
    TurnMismatch,
    #[error("approval expired or is not valid yet")]
    ApprovalWindow,
    #[error("approval token was already used")]
    TokenReused,
    #[error("action denied by allowlist: {0}")]
    Denied(String),
    #[error("action not supported yet: {0}")]
    Unsupported(String),
    #[error("application not found: {0}")]
    AppNotFound(String),
    #[error("invalid key: {0}")]
    InvalidKey(String),
    #[error("command {program} failed: {message}")]
    Command { program: String, message: String },
    #[error("invalid JSON from Hyprland: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid action: {0}")]
    Action(#[from] familiar_core::ActionError),
    #[error("internal state poisoned")]
    Poisoned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DesktopConfig {
    pub dry_run: bool,
    pub allowed_commands: Vec<String>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            dry_run: true,
            allowed_commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    DryRun { summary: String },
    Completed { summary: String },
}

impl Outcome {
    pub fn summary(&self) -> &str {
        match self {
            Self::DryRun { summary } | Self::Completed { summary } => summary,
        }
    }
}
