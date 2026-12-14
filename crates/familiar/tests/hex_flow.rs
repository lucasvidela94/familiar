#![allow(
    clippy::unwrap_used,
    reason = "los tests de integración necesitan permitir unwrap; clippy.toml solo cubre cfg(test)"
)]

use familiar::hex::client::{HexClient, StreamInfo};
use familiar::hex::discovery::Discovery;
use familiar::hex::sse::StreamEvent;
use hound::{SampleFormat, WavSpec, WavWriter};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

struct Response {
    status: u16,
    reason: &'static str,
    content_type: &'static str,
    body: String,
}

impl Response {
    fn json(status: u16, reason: &'static str, value: &Value) -> Self {
        Self {
            status,
            reason,
            content_type: "application/json",
            body: value.to_string(),
        }
    }

    fn empty(status: u16, reason: &'static str) -> Self {
        Self {
            status,
            reason,
            content_type: "application/json",
            body: String::new(),
        }
    }

    fn sse(body: &str) -> Self {
        Self {
            status: 200,
            reason: "OK",
            content_type: "text/event-stream",
            body: body.to_owned(),
        }
    }
}

struct Recorded {
    head: String,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Recorded {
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
    Recorded {
        head,
        body: raw[header_end..header_end + content_length].to_vec(),
    }
}

fn spawn_fake_hex(responses: Vec<Response>) -> (u16, JoinHandle<Vec<Recorded>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let mut requests = Vec::new();
        for response in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_request(&mut stream);
            let reply = format!(
                "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.status,
                response.reason,
                response.content_type,
                response.body.len(),
                response.body
            );
            stream.write_all(reply.as_bytes()).unwrap();
            stream.flush().unwrap();
            requests.push(request);
        }
        requests
    });
    (port, handle)
}

fn client_for(port: u16) -> HexClient {
    HexClient::from_discovery(Discovery {
        port,
        token: "hex-bearer".to_owned(),
        api_version: "2".to_owned(),
        pid: None,
    })
}

fn write_test_wav() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audio.wav");
    let spec = WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(&path, spec).unwrap();
    for sample in [0_i16, 16_384, -16_384, 8_192] {
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
    dir
}

fn assert_header(head: &str, name: &str, expected: &str) {
    let lower = head.to_ascii_lowercase();
    let expected = format!(
        "{}: {}",
        name.to_ascii_lowercase(),
        expected.to_ascii_lowercase()
    );
    assert!(
        lower.contains(&expected),
        "falta header {expected} en:\n{head}"
    );
}

#[test]
fn transcribe_wav_creates_pushes_and_finishes_stream() {
    let dir = write_test_wav();
    let responses = vec![
        Response::json(
            201,
            "Created",
            &json!({
                "id": 3,
                "ownerToken": "hex_secret",
                "model": "cohere_transcribe",
                "language": "es",
                "sampleRate": 16000,
                "sampleFormat": "f32le",
                "partials": false,
                "leaseMs": 10000
            }),
        ),
        Response::empty(204, "No Content"),
        Response::json(
            200,
            "OK",
            &json!({
                "text": "abrí Firefox",
                "segments": [{"segment": 0, "startMs": 0, "endMs": 100, "text": "abrí Firefox"}],
                "durationMs": 100
            }),
        ),
    ];
    let (port, handle) = spawn_fake_hex(responses);
    let client = client_for(port);
    let transcript = client
        .transcribe_wav(&dir.path().join("audio.wav"))
        .unwrap();
    assert_eq!(transcript.text, "abrí Firefox");
    assert_eq!(transcript.duration_ms, 100);
    let requests = handle.join().unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests[0].head.starts_with("POST /streams "));
    assert_header(&requests[0].head, "authorization", "Bearer hex-bearer");
    let create_body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(create_body["sampleFormat"], "f32le");
    assert_eq!(create_body["sampleRate"], 16_000);
    assert!(requests[1].head.starts_with("POST /streams/3/audio "));
    assert_header(&requests[1].head, "x-hex-stream-token", "hex_secret");
    assert_header(
        &requests[1].head,
        "content-type",
        "application/octet-stream",
    );
    assert_eq!(requests[1].body.len(), 4 * 4);
    assert!(requests[2].head.starts_with("POST /streams/3/finish "));
    assert_header(&requests[2].head, "x-hex-stream-token", "hex_secret");
}

#[test]
fn events_reads_sse_with_stream_token() {
    let sse = concat!(
        ": keep-alive\n\n",
        "data: {\"type\":\"segment\",\"segment\":0,\"startMs\":0,\"endMs\":100,\"text\":\"hola\"}\n\n",
        "data: {\"type\":\"final\",\"text\":\"hola\",\"segments\":[],\"durationMs\":100}\n\n"
    );
    let (port, handle) = spawn_fake_hex(vec![Response::sse(sse)]);
    let client = client_for(port);
    let stream = StreamInfo {
        id: 7,
        owner_token: "tok-7".to_owned(),
        model: "m".to_owned(),
        language: "es".to_owned(),
        sample_rate: 16_000,
        sample_format: "f32le".to_owned(),
        partials: false,
        lease_ms: 10_000,
    };
    let events = client.events(&stream).unwrap();
    assert_eq!(events.len(), 2);
    assert!(matches!(&events[0], StreamEvent::Segment { text, .. } if text == "hola"));
    assert!(matches!(&events[1], StreamEvent::Final { text, .. } if text == "hola"));
    let requests = handle.join().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].head.starts_with("GET /streams/7/events "));
    assert_header(&requests[0].head, "x-hex-stream-token", "tok-7");
    assert_header(&requests[0].head, "authorization", "Bearer hex-bearer");
}
