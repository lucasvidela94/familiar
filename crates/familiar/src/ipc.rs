use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use thiserror::Error;

const TIMEOUT: Duration = Duration::from_secs(3);
const HEX: &[u8; 16] = b"0123456789abcdef";

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("IPC error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid IPC JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("could not generate token: {0}")]
    Random(String),
    #[error("IPC protocol: {0}")]
    Protocol(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    PttStart,
    PttStop,
    PttToggle,
    Confirm,
    Reject,
    Cancel,
    Status,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Ok { state: String, message: String },
    Error { message: String },
}

impl Response {
    pub fn ok(state: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Ok {
            state: state.into(),
            message: message.into(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::Error {
            message: message.into(),
        }
    }

    #[must_use]
    pub fn render(&self) -> String {
        match self {
            Self::Ok { state, message } => format!("ok [{state}]: {message}"),
            Self::Error { message } => format!("error: {message}"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Endpoint {
    port: u16,
    token: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Envelope {
    token: String,
    request: Request,
}

pub struct IpcServer {
    path: PathBuf,
    listener: TcpListener,
    endpoint: Endpoint,
}

impl IpcServer {
    pub fn bind_default() -> Result<Self, IpcError> {
        let path = default_endpoint_path();
        Self::bind(&path)
    }

    pub fn bind(path: &Path) -> Result<Self, IpcError> {
        if let Some(parent) = path.parent() {
            prepare_private_dir(parent)?;
        }
        if path.exists() {
            fs::remove_file(path)?;
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let endpoint = Endpoint {
            port,
            token: random_token()?,
        };
        fs::write(path, serde_json::to_vec(&endpoint)?)?;
        secure_file(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            listener,
            endpoint,
        })
    }

    pub fn spawn<F>(&self, handler: F) -> Result<(), IpcError>
    where
        F: Fn(Request) -> Response + Send + Sync + 'static,
    {
        let listener = self.listener.try_clone()?;
        let token = self.endpoint.token.clone();
        let handler = Arc::new(handler);
        thread::spawn(move || {
            for incoming in listener.incoming() {
                let Ok(stream) = incoming else { continue };
                let handler = Arc::clone(&handler);
                let token = token.clone();
                thread::spawn(move || {
                    let _ = handle_connection(stream, &token, handler.as_ref());
                });
            }
        });
        Ok(())
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn handle_connection<F>(mut stream: TcpStream, token: &str, handler: &F) -> Result<(), IpcError>
where
    F: Fn(Request) -> Response,
{
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(());
    }
    let envelope: Envelope = serde_json::from_str(line.trim())?;
    let response = if envelope.token == token {
        handler(envelope.request)
    } else {
        Response::error("invalid token")
    };
    stream.write_all(serde_json::to_string(&response)?.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    Ok(())
}

pub fn send_request(path: &Path, request: Request) -> Result<Response, IpcError> {
    let endpoint: Endpoint = serde_json::from_str(&fs::read_to_string(path)?)?;
    let address = SocketAddr::from(([127, 0, 0, 1], endpoint.port));
    let stream = TcpStream::connect_timeout(&address, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let envelope = Envelope {
        token: endpoint.token,
        request,
    };
    let mut writer = stream.try_clone()?;
    writer.write_all(serde_json::to_string(&envelope)?.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Err(IpcError::Protocol("empty response".to_owned()));
    }
    Ok(serde_json::from_str(line.trim())?)
}

#[must_use]
pub fn default_endpoint_path() -> PathBuf {
    runtime_root().join("ipc.json")
}

fn runtime_root() -> PathBuf {
    if let Some(dir) = env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir).join("familiar");
    }
    let user = env::var_os("USER")
        .or_else(|| env::var_os("USERNAME"))
        .and_then(|value| value.into_string().ok())
        .unwrap_or_else(|| "user".to_owned());
    env::temp_dir().join(format!("familiar-{user}"))
}

fn random_token() -> Result<String, IpcError> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| IpcError::Random(error.to_string()))?;
    let mut token = String::with_capacity(32);
    for byte in bytes {
        token.push(char::from(HEX[usize::from(byte >> 4)]));
        token.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    Ok(token)
}

fn prepare_private_dir(path: &Path) -> Result<(), IpcError> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn secure_file(path: &Path) -> Result<(), IpcError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{IpcError, IpcServer, Request, Response, send_request};

    #[test]
    fn server_and_client_roundtrip_and_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ipc.json");
        let server = IpcServer::bind(&path).unwrap();
        server
            .spawn(|request| Response::ok("idle", format!("{request:?}")))
            .unwrap();
        let response = send_request(&path, Request::Status).unwrap();
        assert_eq!(
            response,
            Response::Ok {
                state: "idle".to_owned(),
                message: "Status".to_owned()
            }
        );
        drop(server);
        assert!(!path.exists());
    }

    #[test]
    fn wrong_token_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ipc.json");
        let server = IpcServer::bind(&path).unwrap();
        server.spawn(|_| Response::ok("idle", "ok")).unwrap();
        let mut endpoint: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        endpoint["token"] = serde_json::Value::String("bad".to_owned());
        std::fs::write(&path, serde_json::to_vec(&endpoint).unwrap()).unwrap();
        let response = send_request(&path, Request::Status).unwrap();
        assert!(matches!(response, Response::Error { .. }));
        let missing = send_request(&dir.path().join("nope.json"), Request::Status);
        assert!(matches!(missing, Err(IpcError::Io(_))));
    }
}
