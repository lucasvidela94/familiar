use crate::agent::AgentError;
use crate::config::ConfigError;
use crate::hex::client::HexError;
use familiar_core::ActionError;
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
    #[error("Hex: {0}")]
    Hex(#[from] HexError),
    #[error("agente: {0}")]
    Agent(#[from] AgentError),
    #[error("entrada/salida: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocolo: {0}")]
    Protocol(String),
}
