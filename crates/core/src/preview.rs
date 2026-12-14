use crate::action::Action;

pub fn preview(action: &Action) -> String {
    match action {
        Action::Observe { app: Some(app) } => format!("Mirar {app}"),
        Action::Observe { app: None } => "Mirar la pantalla".to_owned(),
        Action::OpenApp { app } => format!("Abrir {app}"),
        Action::FocusWindow { title } => format!("Enfocar la ventana «{title}»"),
        Action::TypeText { text } => format!("Escribir «{text}»"),
        Action::Click { x, y } => format!("Hacer clic en ({x}, {y})"),
        Action::KeyPress { key } => format!("Presionar {key}"),
        Action::SendMessage { recipient, body } => {
            format!("Enviar un mensaje a {recipient}: «{body}»")
        }
        Action::DeleteFile { path } => format!("Borrar {path} (no se puede deshacer)"),
        Action::RunCommand { program, args } => {
            if args.is_empty() {
                format!("Ejecutar el comando {program}")
            } else {
                format!("Ejecutar el comando {program} {}", args.join(" "))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::preview;
    use crate::action::Action;

    #[test]
    fn previews_are_stable() {
        let actions = vec![
            Action::Observe {
                app: Some("Nautilus".to_owned()),
            },
            Action::Observe { app: None },
            Action::OpenApp {
                app: "Firefox".to_owned(),
            },
            Action::FocusWindow {
                title: "Notas".to_owned(),
            },
            Action::TypeText {
                text: "hola".to_owned(),
            },
            Action::Click { x: 10, y: -20 },
            Action::KeyPress {
                key: "Control+S".to_owned(),
            },
            Action::SendMessage {
                recipient: "Ana".to_owned(),
                body: "llego tarde".to_owned(),
            },
            Action::DeleteFile {
                path: "/tmp/borrador.txt".to_owned(),
            },
            Action::RunCommand {
                program: "ls".to_owned(),
                args: vec!["-la".to_owned(), "/tmp".to_owned()],
            },
        ];
        let rendered: Vec<String> = actions.iter().map(preview).collect();
        insta::assert_debug_snapshot!("action_previews", rendered);
    }
}
