#![allow(
    clippy::missing_errors_doc,
    reason = "la interfaz pública es chica y los errores están descriptos en docs/architecture.md"
)]
#![allow(
    clippy::must_use_candidate,
    reason = "las funciones puras y getters simples no justifican atributos en cada llamador"
)]

mod commands;
mod runner;

use commands::{default_desktop_dirs, find_desktop_id, wtype_key_args};
use familiar_core::{Action, ActionId, Authorization, TurnId, preview, tier};
use runner::{ProcessRunner, Runner};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DesktopError {
    #[error("acción rechazada por autorización: {0}")]
    Unauthorized(String),
    #[error("la acción no coincide con el token de aprobación")]
    ActionMismatch,
    #[error("el turno no coincide con el token de aprobación")]
    TurnMismatch,
    #[error("la aprobación expiró o aún no es válida")]
    ApprovalWindow,
    #[error("el token de aprobación ya fue usado")]
    TokenReused,
    #[error("acción denegada por la allowlist: {0}")]
    Denied(String),
    #[error("acción no soportada todavía: {0}")]
    Unsupported(String),
    #[error("no se encontró la aplicación: {0}")]
    AppNotFound(String),
    #[error("tecla inválida: {0}")]
    InvalidKey(String),
    #[error("falló el comando {program}: {message}")]
    Command { program: String, message: String },
    #[error("json inválido de Hyprland: {0}")]
    Json(#[from] serde_json::Error),
    #[error("acción inválida: {0}")]
    Action(#[from] familiar_core::ActionError),
    #[error("estado interno bloqueado")]
    Poisoned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DesktopConfig {
    pub dry_run: bool,
    pub allowed_commands: Vec<String>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            dry_run: true,
            allowed_commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    DryRun { summary: String },
    Completed { summary: String },
}

impl Outcome {
    pub fn summary(&self) -> &str {
        match self {
            Self::DryRun { summary } | Self::Completed { summary } => summary,
        }
    }
}

pub struct Desktop {
    config: DesktopConfig,
    runner: Box<dyn Runner + Send>,
    app_dirs: Vec<PathBuf>,
    used: Mutex<HashSet<(TurnId, ActionId, u64)>>,
}

impl Desktop {
    pub fn new(config: DesktopConfig) -> Self {
        Self::with_runner(config, Box::new(ProcessRunner), default_desktop_dirs())
    }

    fn with_runner(
        config: DesktopConfig,
        runner: Box<dyn Runner + Send>,
        app_dirs: Vec<PathBuf>,
    ) -> Self {
        Self {
            config,
            runner,
            app_dirs,
            used: Mutex::new(HashSet::new()),
        }
    }

    pub fn execute(
        &self,
        turn: TurnId,
        action: &Action,
        authorization: &Authorization,
        now_ms: u64,
    ) -> Result<Outcome, DesktopError> {
        self.verify(turn, action, authorization, now_ms)?;
        let summary = preview(action);
        if self.config.dry_run {
            return Ok(Outcome::DryRun { summary });
        }
        match action {
            Action::Observe { app } => self.observe(app.as_deref()),
            Action::OpenApp { app } => self.open_app(app),
            Action::FocusWindow { title } => self.focus_window(title),
            Action::TypeText { text } => self.type_text(text),
            Action::Click { x, y } => self.click(*x, *y),
            Action::KeyPress { key } => self.key_press(key),
            Action::SendMessage { .. } => Err(DesktopError::Unsupported("send_message".to_owned())),
            Action::DeleteFile { path } => self.delete_file(path),
            Action::RunCommand { program, args } => self.run_command(program, args, &summary),
        }
    }

    fn verify(
        &self,
        turn: TurnId,
        action: &Action,
        authorization: &Authorization,
        now_ms: u64,
    ) -> Result<(), DesktopError> {
        let expected = ActionId::of(action)?;
        let action_tier = tier(action);
        match authorization {
            Authorization::Policy => {
                if action_tier.needs_user_approval() {
                    return Err(DesktopError::Unauthorized(
                        "las acciones no read-only requieren aprobación del usuario".to_owned(),
                    ));
                }
                Ok(())
            }
            Authorization::User(token) => {
                if token.action_id() != expected {
                    return Err(DesktopError::ActionMismatch);
                }
                if token.turn() != turn {
                    return Err(DesktopError::TurnMismatch);
                }
                if now_ms > token.expires_at_ms() || now_ms < token.issued_at_ms() {
                    return Err(DesktopError::ApprovalWindow);
                }
                let mut used = self.used.lock().map_err(|_| DesktopError::Poisoned)?;
                if !used.insert((turn, expected, token.issued_at_ms())) {
                    return Err(DesktopError::TokenReused);
                }
                Ok(())
            }
        }
    }

    fn observe(&self, app: Option<&str>) -> Result<Outcome, DesktopError> {
        let output = self
            .runner
            .run("hyprctl", &["-j".to_owned(), "activewindow".to_owned()])?;
        let summary = format_observation(&output.stdout, app)?;
        Ok(Outcome::Completed { summary })
    }

    fn open_app(&self, app: &str) -> Result<Outcome, DesktopError> {
        let desktop_id = find_desktop_id(app, &self.app_dirs)
            .ok_or_else(|| DesktopError::AppNotFound(app.to_owned()))?;
        self.runner.spawn_detached("gtk-launch", &[desktop_id])?;
        Ok(Outcome::Completed {
            summary: format!("Abrir {app}"),
        })
    }

    fn focus_window(&self, title: &str) -> Result<Outcome, DesktopError> {
        let selector = format!("title:{title}");
        self.runner.run(
            "hyprctl",
            &["dispatch".to_owned(), "focuswindow".to_owned(), selector],
        )?;
        Ok(Outcome::Completed {
            summary: format!("Enfocar la ventana «{title}»"),
        })
    }

    fn type_text(&self, text: &str) -> Result<Outcome, DesktopError> {
        self.runner
            .run("wtype", &["--".to_owned(), text.to_owned()])?;
        Ok(Outcome::Completed {
            summary: format!("Escribir «{text}»"),
        })
    }

    fn key_press(&self, key: &str) -> Result<Outcome, DesktopError> {
        let args = wtype_key_args(key)?;
        self.runner.run("wtype", &args)?;
        Ok(Outcome::Completed {
            summary: format!("Presionar {key}"),
        })
    }

    fn click(&self, x: i32, y: i32) -> Result<Outcome, DesktopError> {
        self.runner.run(
            "hyprctl",
            &[
                "dispatch".to_owned(),
                "movecursor".to_owned(),
                x.to_string(),
                y.to_string(),
            ],
        )?;
        self.runner
            .run("ydotool", &["click".to_owned(), "0xC0".to_owned()])?;
        Ok(Outcome::Completed {
            summary: format!("Hacer clic en ({x}, {y})"),
        })
    }

    fn delete_file(&self, path: &str) -> Result<Outcome, DesktopError> {
        self.runner.run(
            "gio",
            &["trash".to_owned(), "--".to_owned(), path.to_owned()],
        )?;
        Ok(Outcome::Completed {
            summary: format!("Mandar a la papelera {path}"),
        })
    }

    fn run_command(
        &self,
        program: &str,
        args: &[String],
        summary: &str,
    ) -> Result<Outcome, DesktopError> {
        if !self
            .config
            .allowed_commands
            .iter()
            .any(|allowed| allowed == program)
        {
            return Err(DesktopError::Denied(format!(
                "{program} no está en desktop.allowed_commands"
            )));
        }
        self.runner.run(program, args)?;
        Ok(Outcome::Completed {
            summary: summary.to_owned(),
        })
    }
}

fn format_observation(raw: &str, app_filter: Option<&str>) -> Result<String, DesktopError> {
    if let Some(filter) = app_filter {
        let clients: Vec<serde_json::Value> = serde_json::from_str(raw)?;
        let filter = filter.to_ascii_lowercase();
        if let Some(client) = clients.iter().find(|client| {
            ["class", "title", "initialClass"].iter().any(|field| {
                client
                    .get(*field)
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|value| value.to_ascii_lowercase().contains(&filter))
            })
        }) {
            return Ok(describe_window(client));
        }
        return Ok(format!("sin ventana que coincida con {filter}"));
    }
    let window: serde_json::Value = serde_json::from_str(raw)?;
    if window.is_null() {
        return Ok("sin ventana activa".to_owned());
    }
    Ok(describe_window(&window))
}

fn describe_window(window: &serde_json::Value) -> String {
    let class = window
        .get("class")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    let title = window
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    format!("ventana activa: {class} — {title}")
}

#[cfg(test)]
mod tests;
