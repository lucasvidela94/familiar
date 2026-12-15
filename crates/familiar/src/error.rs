use crate::agent::AgentError;
use crate::audio::AudioError;
use crate::config::ConfigError;
use crate::hex::client::HexError;
use crate::ipc::IpcError;
use familiar_core::ActionError;
use familiar_desktop::DesktopError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("configuration: {0}")]
    Config(#[from] ConfigError),
    #[error("invalid action JSON: {0}")]
    ActionJson(#[from] serde_json::Error),
    #[error("invalid action: {0}")]
    Action(#[from] ActionError),
    #[error("configuration serialization: {0}")]
    ConfigSerialize(#[from] toml::ser::Error),
    #[error("audio: {0}")]
    Audio(#[from] AudioError),
    #[error("IPC: {0}")]
    Ipc(#[from] IpcError),
    #[error("Hex: {0}")]
    Hex(#[from] HexError),
    #[error("desktop: {0}")]
    Desktop(#[from] DesktopError),
    #[error("agent: {0}")]
    Agent(#[from] AgentError),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol: {0}")]
    Protocol(String),
}
