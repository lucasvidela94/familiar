use crate::tts::TtsConfig;
use familiar_core::APPROVAL_TTL_MS;
use familiar_desktop::DesktopConfig;
use serde::{Deserialize, Serialize};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid TOML configuration: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("HOME or XDG_CONFIG_HOME not found")]
    NoConfigDir,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub hex: HexConfig,
    pub agent: AgentConfig,
    pub approvals: ApprovalsConfig,
    pub desktop: DesktopConfig,
    pub tts: TtsConfig,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HexConfig {
    pub data_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentConfig {
    pub base_url: String,
    pub model: String,
    pub api_key_env: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApprovalsConfig {
    pub ttl_ms: u64,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.deepseek.com".to_owned(),
            model: "deepseek-chat".to_owned(),
            api_key_env: "DEEPSEEK_API_KEY".to_owned(),
        }
    }
}

impl Default for ApprovalsConfig {
    fn default() -> Self {
        Self {
            ttl_ms: APPROVAL_TTL_MS,
        }
    }
}

impl Config {
    pub fn default_path() -> Result<PathBuf, ConfigError> {
        let xdg = env::var_os("XDG_CONFIG_HOME");
        let home = env::var_os("HOME").map(PathBuf::from);
        config_dir_from(xdg, home).map(|dir| dir.join("familiar").join("config.toml"))
    }

    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        match fs::read_to_string(path) {
            Ok(contents) => Self::from_toml(&contents),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(ConfigError::Read {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    pub fn from_toml(contents: &str) -> Result<Self, ConfigError> {
        Ok(toml::from_str(contents)?)
    }
}

fn config_dir_from(
    xdg_config_home: Option<OsString>,
    home: Option<PathBuf>,
) -> Result<PathBuf, ConfigError> {
    if let Some(path) = xdg_config_home.filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    home.map(|path| path.join(".config"))
        .ok_or(ConfigError::NoConfigDir)
}

#[cfg(test)]
mod tests {
    use super::{Config, ConfigError, config_dir_from};
    use std::ffi::OsString;
    use std::path::PathBuf;

    #[test]
    fn defaults_are_valid() {
        let config = Config::default();
        assert_eq!(config.language, None);
        assert_eq!(config.hex.data_dir, None);
        assert_eq!(config.agent.base_url, "https://api.deepseek.com");
        assert_eq!(config.agent.api_key_env, "DEEPSEEK_API_KEY");
        assert_eq!(config.approvals.ttl_ms, familiar_core::APPROVAL_TTL_MS);
    }

    #[test]
    fn parses_partial_toml_with_defaults() {
        let parsed = Config::from_toml(
            r#"
            [agent]
            model = "deepseek-v4.1-flash"
            "#,
        )
        .unwrap();
        assert_eq!(parsed.agent.model, "deepseek-v4.1-flash");
        assert_eq!(parsed.agent.api_key_env, "DEEPSEEK_API_KEY");
        assert_eq!(parsed.approvals.ttl_ms, familiar_core::APPROVAL_TTL_MS);
    }

    #[test]
    fn rejects_unknown_fields() {
        let error = Config::from_toml("[agent]\nunknown = 1\n").unwrap_err();
        assert!(matches!(error, ConfigError::Parse(_)));
    }

    #[test]
    fn config_dir_prefers_xdg_over_home() {
        let dir = config_dir_from(
            Some(OsString::from("/tmp/xdg")),
            Some(PathBuf::from("/home/me")),
        )
        .unwrap();
        assert_eq!(dir, PathBuf::from("/tmp/xdg"));
    }

    #[test]
    fn config_dir_falls_back_to_home() {
        let dir = config_dir_from(None, Some(PathBuf::from("/home/me"))).unwrap();
        assert_eq!(dir, PathBuf::from("/home/me/.config"));
    }
}
