#![allow(
    clippy::missing_errors_doc,
    reason = "public interface is small and errors are described in docs/architecture.md"
)]
#![allow(
    clippy::must_use_candidate,
    reason = "pure functions and simple getters do not justify attributes on every caller"
)]

mod actions;
mod commands;
mod runner;
mod types;

use commands::default_desktop_dirs;
use familiar_core::{Action, ActionId, Authorization, TurnId, preview, tier};
use familiar_i18n::Lang;
use runner::{ProcessRunner, Runner};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
pub use types::{DesktopConfig, DesktopError, Outcome};

pub struct Desktop {
    config: DesktopConfig,
    runner: Box<dyn Runner + Send>,
    app_dirs: Vec<PathBuf>,
    used: Mutex<HashSet<(TurnId, ActionId, u64)>>,
    lang: Lang,
}

impl Desktop {
    pub fn new(config: DesktopConfig, lang: Lang) -> Self {
        Self::with_runner(
            config,
            Box::new(ProcessRunner),
            default_desktop_dirs(),
            lang,
        )
    }

    fn with_runner(
        config: DesktopConfig,
        runner: Box<dyn Runner + Send>,
        app_dirs: Vec<PathBuf>,
        lang: Lang,
    ) -> Self {
        Self {
            config,
            runner,
            app_dirs,
            used: Mutex::new(HashSet::new()),
            lang,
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
        let summary = preview(self.lang, action);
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
                        "non read-only actions require user approval".to_owned(),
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
}

#[cfg(test)]
mod tests;
