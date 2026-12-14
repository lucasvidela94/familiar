#![allow(
    clippy::unwrap_used,
    reason = "los tests de integración necesitan permitir unwrap; clippy.toml solo cubre cfg(test)"
)]

use familiar::agent::{AgentClient, AgentError};
use familiar::config::AgentConfig;
use familiar::session;
use familiar_core::Action;
use serde_json::{Value, json};
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

fn tool_call_body(action: &Action) -> String {
    let arguments = serde_json::to_string(action).unwrap();
    json!({
        "choices": [{
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": { "name": "propose_action", "arguments": arguments }
                }]
            }
        }]
    })
    .to_string()
}

struct RecordedRequest {
    head: String,
    body: Value,
}

fn read_request(stream: &mut TcpStream) -> RecordedRequest {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut raw = Vec::new();
    let mut buffer = [0_u8; 4096];
    let header_end;
    loop {
        let read = stream.read(&mut buffer).unwrap();
        assert!(read > 0, "conexión cerrada antes de headers");
        raw.extend_from_slice(&buffer[..read]);
        if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            header_end = position + 4;
            break;
        }
    }
    let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
    let content_length = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);
    while raw.len() < header_end + content_length {
        let read = stream.read(&mut buffer).unwrap();
        assert!(read > 0, "conexión cerrada antes del body");
        raw.extend_from_slice(&buffer[..read]);
    }
    let body = serde_json::from_slice(&raw[header_end..header_end + content_length]).unwrap();
    RecordedRequest { head, body }
}

fn spawn_fake_agent(response_body: String) -> (String, JoinHandle<RecordedRequest>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        stream.write_all(response.as_bytes()).unwrap();
        stream.flush().unwrap();
        request
    });
    (base_url, handle)
}

fn config_for(base_url: &str) -> AgentConfig {
    AgentConfig {
        base_url: base_url.to_owned(),
        model: "fake-model".to_owned(),
        api_key_env: "FAMILIAR_TEST_UNUSED_KEY".to_owned(),
    }
}

fn client_for(base_url: &str) -> AgentClient {
    AgentClient::with_api_key(&config_for(base_url), "test-key".to_owned()).unwrap()
}

fn run_session(action: &Action, input_text: &str) -> (String, RecordedRequest) {
    let (base_url, handle) = spawn_fake_agent(tool_call_body(action));
    let client = client_for(&base_url);
    let mut input = Cursor::new(input_text.as_bytes().to_vec());
    let mut output = Vec::new();
    session::run_with_agent("probá algo", &client, &mut input, &mut output).unwrap();
    let request = handle.join().unwrap();
    (String::from_utf8(output).unwrap(), request)
}

#[test]
fn agent_sends_tool_request_and_parses_tool_call() {
    let action = Action::OpenApp {
        app: "Firefox".to_owned(),
    };
    let (base_url, handle) = spawn_fake_agent(tool_call_body(&action));
    let client = client_for(&base_url);
    let proposed = client.propose("abrí Firefox").unwrap();
    assert_eq!(proposed, action);
    let request = handle.join().unwrap();
    assert!(
        request
            .head
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key")
    );
    assert_eq!(request.body["model"], "fake-model");
    assert_eq!(request.body["messages"][1]["content"], "abrí Firefox");
    assert_eq!(
        request.body["tools"][0]["function"]["name"],
        "propose_action"
    );
}

#[test]
fn agent_parses_json_content_fallback() {
    let body = json!({
        "choices": [{
            "message": {
                "role": "assistant",
                "content": "```json\n{\"kind\":\"observe\",\"app\":\"Nautilus\"}\n```"
            }
        }]
    })
    .to_string();
    let (base_url, handle) = spawn_fake_agent(body);
    let client = client_for(&base_url);
    let proposed = client.propose("mirá Nautilus").unwrap();
    assert_eq!(
        proposed,
        Action::Observe {
            app: Some("Nautilus".to_owned())
        }
    );
    handle.join().unwrap();
}

#[test]
fn agent_reports_missing_api_key_without_network() {
    let config = AgentConfig {
        base_url: "http://127.0.0.1:1".to_owned(),
        model: "fake".to_owned(),
        api_key_env: "FAMILIAR_TEST_KEY_THAT_DOES_NOT_EXIST".to_owned(),
    };
    let error = AgentClient::from_config(&config).err().unwrap();
    assert!(matches!(error, AgentError::MissingApiKey(_)));
}

#[test]
fn session_confirms_reversible_action_and_dry_runs() {
    let action = Action::OpenApp {
        app: "Firefox".to_owned(),
    };
    let (output, _request) = run_session(&action, "s\n");
    assert!(output.contains("Acción propuesta: Abrir Firefox"));
    assert!(output.contains("Riesgo: reversible"));
    assert!(output.contains("[s] confirmar / [n] rechazar / [c] cancelar"));
    assert!(output.contains("dry-run [usuario]: Abrir Firefox"));
}

#[test]
fn session_rejects_action() {
    let action = Action::OpenApp {
        app: "Firefox".to_owned(),
    };
    let (output, _request) = run_session(&action, "n\n");
    assert!(output.contains("Acción rechazada."));
    assert!(!output.contains("dry-run"));
}

#[test]
fn session_readonly_action_runs_without_confirmation() {
    let action = Action::Observe {
        app: Some("Nautilus".to_owned()),
    };
    let (output, _request) = run_session(&action, "");
    assert!(output.contains("dry-run [política]: Mirar Nautilus"));
    assert!(!output.contains("Acción propuesta"));
}

#[test]
fn session_high_impact_shows_consequence() {
    let action = Action::DeleteFile {
        path: "/tmp/x".to_owned(),
    };
    let (output, _request) = run_session(&action, "s\n");
    assert!(output.contains("Riesgo: alto impacto"));
    assert!(output.contains("no se puede deshacer"));
    assert!(output.contains("dry-run [usuario]: Borrar /tmp/x"));
}
