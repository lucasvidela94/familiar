use crate::clock;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TtsError {
    #[error("TTS is disabled or has no model configured")]
    NotConfigured,
    #[error("TTS command {program} failed: {message}")]
    Command { program: String, message: String },
    #[error("TTS was cancelled")]
    Cancelled,
    #[error("TTS I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TtsConfig {
    pub enabled: bool,
    pub command: String,
    pub model: Option<PathBuf>,
    pub player: String,
}

impl Default for TtsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            command: "piper".to_owned(),
            model: None,
            player: "pw-play".to_owned(),
        }
    }
}

#[derive(Clone)]
pub struct Speaker {
    inner: Arc<Inner>,
}

struct Inner {
    config: TtsConfig,
    active: Mutex<Option<Active>>,
}

#[derive(Clone)]
struct Active {
    cancel: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
}

impl Active {
    fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        let child = self.child.lock().ok().and_then(|mut guard| guard.take());
        if let Some(mut child) = child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Speaker {
    #[must_use]
    pub fn new(config: TtsConfig) -> Self {
        Self {
            inner: Arc::new(Inner {
                config,
                active: Mutex::new(None),
            }),
        }
    }

    pub fn speak(&self, text: &str) {
        self.stop();
        if !self.inner.config.enabled || self.inner.config.model.is_none() || text.trim().is_empty()
        {
            return;
        }
        let active = Active {
            cancel: Arc::new(AtomicBool::new(false)),
            child: Arc::new(Mutex::new(None)),
        };
        if let Ok(mut guard) = self.inner.active.lock() {
            *guard = Some(active.clone());
        }
        let config = self.inner.config.clone();
        let text = text.to_owned();
        thread::spawn(move || {
            let _ = synthesize_and_play(&config, &text, &active);
        });
    }

    pub fn stop(&self) {
        let active = self
            .inner
            .active
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        if let Some(active) = active {
            active.stop();
        }
    }

    pub fn speak_blocking(&self, text: &str) -> Result<(), TtsError> {
        if !self.inner.config.enabled || self.inner.config.model.is_none() {
            return Err(TtsError::NotConfigured);
        }
        let active = Active {
            cancel: Arc::new(AtomicBool::new(false)),
            child: Arc::new(Mutex::new(None)),
        };
        synthesize_and_play(&self.inner.config, text, &active)
    }
}

fn synthesize_and_play(config: &TtsConfig, text: &str, active: &Active) -> Result<(), TtsError> {
    let model = config.model.as_ref().ok_or(TtsError::NotConfigured)?;
    let wav = temp_wav_path();
    let mut args = vec![
        "--model".to_owned(),
        model.display().to_string(),
        "--output_file".to_owned(),
        wav.display().to_string(),
    ];
    run_command(&config.command, &args, Some(text), active)?;
    if active.cancel.load(Ordering::SeqCst) {
        let _ = fs::remove_file(&wav);
        return Err(TtsError::Cancelled);
    }
    args.clear();
    args.push(wav.display().to_string());
    let result = run_command(&config.player, &args, None, active);
    let _ = fs::remove_file(&wav);
    result
}

fn run_command(
    program: &str,
    args: &[String],
    stdin_text: Option<&str>,
    active: &Active,
) -> Result<(), TtsError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(if stdin_text.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    let mut child = command.spawn().map_err(|error| TtsError::Command {
        program: program.to_owned(),
        message: error.to_string(),
    })?;
    if let Some(text) = stdin_text
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin.write_all(text.as_bytes())?;
    }
    if let Ok(mut guard) = active.child.lock() {
        *guard = Some(child);
    }
    wait_for_child(program, active)
}

fn wait_for_child(program: &str, active: &Active) -> Result<(), TtsError> {
    let started = Instant::now();
    loop {
        if active.cancel.load(Ordering::SeqCst) {
            active.stop();
            return Err(TtsError::Cancelled);
        }
        let status = {
            let mut guard = active.child.lock().map_err(|_| TtsError::Command {
                program: program.to_owned(),
                message: "child state poisoned".to_owned(),
            })?;
            match guard.as_mut() {
                Some(child) => child.try_wait().map_err(|error| TtsError::Command {
                    program: program.to_owned(),
                    message: error.to_string(),
                })?,
                None => return Err(TtsError::Cancelled),
            }
        };
        if let Some(status) = status {
            if status.success() {
                return Ok(());
            }
            return Err(TtsError::Command {
                program: program.to_owned(),
                message: format!("exit code {:?}", status.code()),
            });
        }
        if started.elapsed() > Duration::from_secs(20) {
            active.stop();
            return Err(TtsError::Command {
                program: program.to_owned(),
                message: "timed out".to_owned(),
            });
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn temp_wav_path() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let stamp = clock::now_ms();
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "familiar-tts-{}-{stamp}-{sequence}.wav",
        std::process::id()
    ))
}

#[must_use]
pub fn is_configured(config: &TtsConfig) -> bool {
    config.enabled
        && config
            .model
            .as_ref()
            .is_some_and(|path| Path::new(path).exists())
}
