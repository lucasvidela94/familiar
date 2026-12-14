use crate::config::ConfigError;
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
}
