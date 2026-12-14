use serde::Deserialize;
use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DiscoveryError {
    #[error("no se encontró XDG_DATA_HOME ni HOME")]
    NoDataDir,
    #[error("no se pudo leer {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("discovery JSON inválido: {0}")]
    Json(#[from] serde_json::Error),
    #[error("discovery inválido: {0}")]
    Invalid(&'static str),
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovery {
    pub port: u16,
    pub token: String,
    pub api_version: String,
    #[serde(default)]
    pub pid: Option<u32>,
}

impl fmt::Debug for Discovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Discovery")
            .field("port", &self.port)
            .field("token", &"<redacted>")
            .field("api_version", &self.api_version)
            .field("pid", &self.pid)
            .finish()
    }
}

impl Discovery {
    pub fn default_data_dir() -> Result<PathBuf, DiscoveryError> {
        let xdg = env::var_os("XDG_DATA_HOME");
        let home = env::var_os("HOME").map(PathBuf::from);
        data_dir_from(xdg, home).map(|dir| dir.join("hex"))
    }

    pub fn load_default() -> Result<Self, DiscoveryError> {
        let dir = Self::default_data_dir()?;
        Self::load_from_dir(&dir)
    }

    pub fn load_from_dir(data_dir: &Path) -> Result<Self, DiscoveryError> {
        Self::load(&data_dir.join("local-api.json"))
    }

    pub fn load(path: &Path) -> Result<Self, DiscoveryError> {
        let contents = fs::read_to_string(path).map_err(|source| DiscoveryError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let discovery: Self = serde_json::from_str(&contents)?;
        discovery.validate()?;
        Ok(discovery)
    }

    pub fn validate(&self) -> Result<(), DiscoveryError> {
        if self.port == 0 {
            return Err(DiscoveryError::Invalid("el puerto no puede ser cero"));
        }
        if self.token.trim().is_empty() {
            return Err(DiscoveryError::Invalid("el token está vacío"));
        }
        if self.api_version.trim().is_empty() {
            return Err(DiscoveryError::Invalid("apiVersion está vacío"));
        }
        Ok(())
    }

    #[must_use]
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

fn data_dir_from(
    xdg_data_home: Option<OsString>,
    home: Option<PathBuf>,
) -> Result<PathBuf, DiscoveryError> {
    if let Some(path) = xdg_data_home.filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    home.map(|path| path.join(".local").join("share"))
        .ok_or(DiscoveryError::NoDataDir)
}

#[cfg(test)]
mod tests {
    use super::{Discovery, DiscoveryError, data_dir_from};
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn loads_valid_discovery_and_redacts_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("local-api.json");
        fs::write(
            &path,
            r#"{"port":41234,"token":"secret-token","apiVersion":"2","pid":99}"#,
        )
        .unwrap();
        let discovery = Discovery::load(&path).unwrap();
        assert_eq!(discovery.port, 41_234);
        assert_eq!(discovery.api_version, "2");
        assert_eq!(discovery.pid, Some(99));
        assert_eq!(discovery.base_url(), "http://127.0.0.1:41234");
        let rendered = format!("{discovery:?}");
        assert!(rendered.contains("<redacted>"));
        assert!(!rendered.contains("secret-token"));
    }

    #[test]
    fn rejects_zero_port() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("local-api.json");
        fs::write(&path, r#"{"port":0,"token":"x","apiVersion":"2"}"#).unwrap();
        let error = Discovery::load(&path).unwrap_err();
        assert!(matches!(error, DiscoveryError::Invalid(_)));
    }

    #[test]
    fn data_dir_prefers_xdg() {
        let dir = data_dir_from(
            Some(OsString::from("/tmp/xdg")),
            Some(PathBuf::from("/home/me")),
        )
        .unwrap();
        assert_eq!(dir, PathBuf::from("/tmp/xdg"));
    }

    #[test]
    fn data_dir_falls_back_to_home() {
        let dir = data_dir_from(None, Some(PathBuf::from("/home/me"))).unwrap();
        assert_eq!(dir, PathBuf::from("/home/me/.local/share"));
    }
}
