#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    reason = "TTS integration tests use fake piper/player scripts"
)]

use familiar::tts::{Speaker, TtsConfig, TtsError};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn write_executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).unwrap();
}

#[test]
fn synthesizes_and_plays_with_configured_commands() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path();
    let piper = dir.path().join("piper");
    let player = dir.path().join("player");
    let model = dir.path().join("voice.onnx");
    fs::write(&model, b"fake model").unwrap();
    write_executable(
        &piper,
        &format!(
            "#!/bin/sh\nout=\"\"\nwhile [ $# -gt 0 ]; do case \"$1\" in --output_file) out=\"$2\"; shift 2;; --model) model=\"$2\"; shift 2;; *) shift;; esac; done\ncat > '{log}/piper-text.txt'\nprintf 'fakewav' > \"$out\"\nprintf '%s\\n' \"$model\" > '{log}/piper-model.txt'\n",
            log = log.display()
        ),
    );
    write_executable(
        &player,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$1\" > '{log}/player-path.txt'\ncp \"$1\" '{log}/player-copy.wav'\n",
            log = log.display()
        ),
    );
    let speaker = Speaker::new(TtsConfig {
        enabled: true,
        command: piper.display().to_string(),
        model: Some(model.clone()),
        player: player.display().to_string(),
    });
    speaker.speak_blocking("hello from familiar").unwrap();
    let text = fs::read_to_string(log.join("piper-text.txt")).unwrap();
    assert_eq!(text, "hello from familiar");
    let model_seen = fs::read_to_string(log.join("piper-model.txt")).unwrap();
    assert_eq!(model_seen.trim(), model.display().to_string());
    let player_path = fs::read_to_string(log.join("player-path.txt")).unwrap();
    assert!(
        Path::new(player_path.trim())
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
    );
    assert!(log.join("player-copy.wav").exists());
    assert!(!Path::new(player_path.trim()).exists());
}

#[test]
fn unconfigured_speaker_is_a_noop_for_async_and_errors_for_blocking() {
    let speaker = Speaker::new(TtsConfig::default());
    speaker.speak("hello");
    assert!(matches!(
        speaker.speak_blocking("hello"),
        Err(TtsError::NotConfigured)
    ));
    let disabled = Speaker::new(TtsConfig {
        enabled: false,
        command: "piper".to_owned(),
        model: Some("/tmp/voice.onnx".into()),
        player: "pw-play".to_owned(),
    });
    assert!(matches!(
        disabled.speak_blocking("hello"),
        Err(TtsError::NotConfigured)
    ));
}
