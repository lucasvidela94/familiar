use crate::action::Action;
use familiar_i18n::{Key, Lang, trf};

pub fn preview(lang: Lang, action: &Action) -> String {
    match action {
        Action::Observe { app: Some(app) } => trf(lang, Key::PreviewObserveApp, &[("app", app)]),
        Action::Observe { app: None } => {
            familiar_i18n::tr(lang, Key::PreviewObserveScreen).to_owned()
        }
        Action::OpenApp { app } => trf(lang, Key::PreviewOpenApp, &[("app", app)]),
        Action::FocusWindow { title } => trf(lang, Key::PreviewFocusWindow, &[("title", title)]),
        Action::TypeText { text } => trf(lang, Key::PreviewTypeText, &[("text", text)]),
        Action::Click { x, y } => {
            let x = x.to_string();
            let y = y.to_string();
            trf(lang, Key::PreviewClick, &[("x", &x), ("y", &y)])
        }
        Action::KeyPress { key } => trf(lang, Key::PreviewKeyPress, &[("key", key)]),
        Action::SendMessage { recipient, body } => trf(
            lang,
            Key::PreviewSendMessage,
            &[("recipient", recipient), ("body", body)],
        ),
        Action::DeleteFile { path } => trf(lang, Key::PreviewDeleteFile, &[("path", path)]),
        Action::RunCommand { program, args } => {
            if args.is_empty() {
                trf(lang, Key::PreviewRunCommand, &[("program", program)])
            } else {
                let args = args.join(" ");
                trf(
                    lang,
                    Key::PreviewRunCommandArgs,
                    &[("program", program), ("args", &args)],
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::preview;
    use crate::action::Action;
    use familiar_i18n::Lang;

    fn actions() -> Vec<Action> {
        vec![
            Action::Observe {
                app: Some("Nautilus".to_owned()),
            },
            Action::Observe { app: None },
            Action::OpenApp {
                app: "Firefox".to_owned(),
            },
            Action::FocusWindow {
                title: "Notes".to_owned(),
            },
            Action::TypeText {
                text: "hello".to_owned(),
            },
            Action::Click { x: 10, y: -20 },
            Action::KeyPress {
                key: "Control+S".to_owned(),
            },
            Action::SendMessage {
                recipient: "Ana".to_owned(),
                body: "late".to_owned(),
            },
            Action::DeleteFile {
                path: "/tmp/draft.txt".to_owned(),
            },
            Action::RunCommand {
                program: "ls".to_owned(),
                args: vec!["-la".to_owned(), "/tmp".to_owned()],
            },
        ]
    }

    #[test]
    fn previews_are_stable_in_english() {
        let rendered: Vec<String> = actions()
            .iter()
            .map(|action| preview(Lang::En, action))
            .collect();
        insta::assert_debug_snapshot!("action_previews_en", rendered);
    }

    #[test]
    fn previews_are_stable_in_spanish() {
        let rendered: Vec<String> = actions()
            .iter()
            .map(|action| preview(Lang::Es, action))
            .collect();
        insta::assert_debug_snapshot!("action_previews_es", rendered);
    }
}
