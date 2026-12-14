use crate::agent::AgentError;
use crate::audio::AudioError;
use crate::config::ConfigError;
use crate::hex::client::HexError;
use familiar_core::ActionError;
use familiar_desktop::DesktopError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("configuración: {0}")]
    Config(#[from] ConfigError),
    #[error("json de acción inválido: {0}")]
    ActionJson(#[from] serde_json::Error),
    #[error("acción inválida: {0}")]
    Action(#[from] ActionError),
    #[error("serialización de configuración: {0}")]
    ConfigSerialize(#[from] toml::ser::Error),
    #[error("audio: {0}")]
    Audio(#[from] AudioError),
    #[error("Hex: {0}")]
    Hex(#[from] HexError),
    #[error("escritorio: {0}")]
    Desktop(#[from] DesktopError),
    #[error("agente: {0}")]
    Agent(#[from] AgentError),
    #[error("entrada/salida: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocolo: {0}")]
    Protocol(String),
}
