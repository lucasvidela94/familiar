use crate::commands::{find_desktop_id, wtype_key_args};
use crate::{Desktop, DesktopError, Outcome};
use familiar_i18n::{Key, Lang, trf};

impl Desktop {
    pub(super) fn observe(&self, app: Option<&str>) -> Result<Outcome, DesktopError> {
        let output = self
            .runner
            .run("hyprctl", &["-j".to_owned(), "activewindow".to_owned()])?;
        let summary = format_observation(self.lang, &output.stdout, app)?;
        Ok(Outcome::Completed { summary })
    }

    pub(super) fn open_app(&self, app: &str) -> Result<Outcome, DesktopError> {
        let desktop_id = find_desktop_id(app, &self.app_dirs)
            .ok_or_else(|| DesktopError::AppNotFound(app.to_owned()))?;
        self.runner.spawn_detached("gtk-launch", &[desktop_id])?;
        Ok(Outcome::Completed {
            summary: trf(self.lang, Key::PreviewOpenApp, &[("app", app)]),
        })
    }

    pub(super) fn focus_window(&self, title: &str) -> Result<Outcome, DesktopError> {
        let selector = format!("title:{title}");
        self.runner.run(
            "hyprctl",
            &["dispatch".to_owned(), "focuswindow".to_owned(), selector],
        )?;
        Ok(Outcome::Completed {
            summary: trf(self.lang, Key::PreviewFocusWindow, &[("title", title)]),
        })
    }

    pub(super) fn type_text(&self, text: &str) -> Result<Outcome, DesktopError> {
        self.runner
            .run("wtype", &["--".to_owned(), text.to_owned()])?;
        Ok(Outcome::Completed {
            summary: trf(self.lang, Key::PreviewTypeText, &[("text", text)]),
        })
    }

    pub(super) fn key_press(&self, key: &str) -> Result<Outcome, DesktopError> {
        let args = wtype_key_args(key)?;
        self.runner.run("wtype", &args)?;
        Ok(Outcome::Completed {
            summary: trf(self.lang, Key::PreviewKeyPress, &[("key", key)]),
        })
    }

    pub(super) fn click(&self, x: i32, y: i32) -> Result<Outcome, DesktopError> {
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
        let x_text = x.to_string();
        let y_text = y.to_string();
        Ok(Outcome::Completed {
            summary: trf(
                self.lang,
                Key::PreviewClick,
                &[("x", &x_text), ("y", &y_text)],
            ),
        })
    }

    pub(super) fn delete_file(&self, path: &str) -> Result<Outcome, DesktopError> {
        self.runner.run(
            "gio",
            &["trash".to_owned(), "--".to_owned(), path.to_owned()],
        )?;
        Ok(Outcome::Completed {
            summary: trf(self.lang, Key::SummaryMoveToTrash, &[("path", path)]),
        })
    }

    pub(super) fn run_command(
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
                "{program} is not in desktop.allowed_commands"
            )));
        }
        self.runner.run(program, args)?;
        Ok(Outcome::Completed {
            summary: summary.to_owned(),
        })
    }
}

fn format_observation(
    lang: Lang,
    raw: &str,
    app_filter: Option<&str>,
) -> Result<String, DesktopError> {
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
            return Ok(describe_window(lang, client));
        }
        return Ok(trf(
            lang,
            Key::SummaryNoWindowMatching,
            &[("filter", &filter)],
        ));
    }
    let window: serde_json::Value = serde_json::from_str(raw)?;
    if window.is_null() {
        return Ok(familiar_i18n::tr(lang, Key::SummaryNoActiveWindow).to_owned());
    }
    Ok(describe_window(lang, &window))
}

fn describe_window(lang: Lang, window: &serde_json::Value) -> String {
    let class = window
        .get("class")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    let title = window
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    trf(
        lang,
        Key::SummaryObservedWindow,
        &[("class", class), ("title", title)],
    )
}
