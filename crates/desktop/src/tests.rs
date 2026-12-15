#![allow(
    clippy::unwrap_used,
    reason = "desktop adapter unit tests with a fake runner"
)]

use super::*;
use crate::runner::{CommandOutput, Runner};
use familiar_core::{Effect, Event, SessionMachine};
use familiar_i18n::Lang;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Call {
    program: String,
    args: Vec<String>,
    spawned: bool,
}

#[derive(Default)]
struct FakeState {
    calls: Vec<Call>,
    outputs: VecDeque<Result<String, DesktopError>>,
}

#[derive(Clone, Default)]
struct FakeRunner {
    state: Arc<Mutex<FakeState>>,
}

impl FakeRunner {
    fn push_output(&self, output: Result<String, DesktopError>) {
        self.state.lock().unwrap().outputs.push_back(output);
    }

    fn calls(&self) -> Vec<Call> {
        self.state.lock().unwrap().calls.clone()
    }
}

impl Runner for FakeRunner {
    fn run(&self, program: &str, args: &[String]) -> Result<CommandOutput, DesktopError> {
        let mut state = self.state.lock().unwrap();
        state.calls.push(Call {
            program: program.to_owned(),
            args: args.to_vec(),
            spawned: false,
        });
        match state.outputs.pop_front() {
            Some(Ok(stdout)) => Ok(CommandOutput { stdout }),
            Some(Err(error)) => Err(error),
            None => Ok(CommandOutput::default()),
        }
    }

    fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), DesktopError> {
        let mut state = self.state.lock().unwrap();
        state.calls.push(Call {
            program: program.to_owned(),
            args: args.to_vec(),
            spawned: true,
        });
        Ok(())
    }
}

fn fake_desktop(config: DesktopConfig, desktop_dirs: Vec<PathBuf>) -> (Desktop, FakeRunner) {
    let runner = FakeRunner::default();
    let handle = runner.clone();
    let desktop = Desktop::with_runner(config, Box::new(runner), desktop_dirs, Lang::En);
    (desktop, handle)
}

fn approved(action: &Action) -> (TurnId, Authorization) {
    let mut machine = SessionMachine::new();
    let effects = machine.apply(Event::SubmitText {
        text: "test".to_owned(),
    });
    let turn = match effects.first() {
        Some(Effect::RequestPlan { turn, .. }) => *turn,
        _ => TurnId::new(0),
    };
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: action.clone(),
        now_ms: 1_000,
    });
    let action_id = match effects.first() {
        Some(Effect::RequestConfirmation { action_id, .. }) => *action_id,
        _ => ActionId::of(action).unwrap(),
    };
    let effects = machine.apply(Event::Confirm {
        turn,
        action_id,
        now_ms: 1_500,
    });
    match effects.into_iter().next() {
        Some(Effect::Execute { authorization, .. }) => (turn, authorization),
        _ => (turn, Authorization::Policy),
    }
}

fn desktop_dir_with_firefox() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("firefox.desktop"),
        "[Desktop Entry]\nName=Firefox\nExec=firefox %u\n",
    )
    .unwrap();
    dir
}

#[test]
fn dry_run_by_default_does_not_call_runner() {
    let (desktop, runner) = fake_desktop(DesktopConfig::default(), Vec::new());
    let action = Action::Observe { app: None };
    let outcome = desktop
        .execute(TurnId::new(1), &action, &Authorization::Policy, 10)
        .unwrap();
    assert_eq!(
        outcome,
        Outcome::DryRun {
            summary: "Look at the screen".to_owned()
        }
    );
    assert_eq!(runner.calls(), Vec::new());
}

#[test]
fn observe_parses_hyprctl_activewindow() {
    let config = DesktopConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
    };
    let (desktop, runner) = fake_desktop(config, Vec::new());
    runner.push_output(Ok(
        r#"{"class":"firefox","title":"Mozilla Firefox"}"#.to_owned()
    ));
    let action = Action::Observe { app: None };
    let outcome = desktop
        .execute(TurnId::new(1), &action, &Authorization::Policy, 10)
        .unwrap();
    assert_eq!(
        outcome.summary(),
        "active window: firefox — Mozilla Firefox"
    );
    assert_eq!(
        runner.calls()[0],
        Call {
            program: "hyprctl".to_owned(),
            args: vec!["-j".to_owned(), "activewindow".to_owned()],
            spawned: false,
        }
    );
}

#[test]
fn open_app_uses_desktop_entry_and_spawns_without_shell() {
    let dir = desktop_dir_with_firefox();
    let config = DesktopConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
    };
    let (desktop, runner) = fake_desktop(config, vec![dir.path().to_path_buf()]);
    let action = Action::OpenApp {
        app: "Firefox".to_owned(),
    };
    let (turn, authorization) = approved(&action);
    let outcome = desktop
        .execute(turn, &action, &authorization, 2_000)
        .unwrap();
    assert_eq!(
        outcome,
        Outcome::Completed {
            summary: "Open Firefox".to_owned()
        }
    );
    assert_eq!(
        runner.calls(),
        vec![Call {
            program: "gtk-launch".to_owned(),
            args: vec!["firefox.desktop".to_owned()],
            spawned: true,
        }]
    );
}

#[test]
fn approvals_are_verified_and_single_use() {
    let config = DesktopConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
    };
    let (desktop, _runner) = fake_desktop(config, Vec::new());
    let action = Action::KeyPress {
        key: "Escape".to_owned(),
    };
    assert!(matches!(
        desktop.execute(TurnId::new(1), &action, &Authorization::Policy, 2_000),
        Err(DesktopError::Unauthorized(_))
    ));
    let (turn, authorization) = approved(&action);
    assert!(matches!(
        desktop.execute(TurnId::new(turn.get() + 1), &action, &authorization, 2_000),
        Err(DesktopError::TurnMismatch)
    ));
    assert!(matches!(
        desktop.execute(turn, &action, &authorization, 50_000),
        Err(DesktopError::ApprovalWindow)
    ));
    desktop
        .execute(turn, &action, &authorization, 2_000)
        .unwrap();
    assert!(matches!(
        desktop.execute(turn, &action, &authorization, 2_000),
        Err(DesktopError::TokenReused)
    ));
    let other = Action::TypeText {
        text: "hola".to_owned(),
    };
    let (other_turn, other_auth) = approved(&other);
    assert!(matches!(
        desktop.execute(other_turn, &action, &other_auth, 2_000),
        Err(DesktopError::ActionMismatch)
    ));
}

#[test]
fn run_command_requires_allowlist_and_never_uses_shell() {
    let config = DesktopConfig {
        dry_run: false,
        allowed_commands: vec!["echo".to_owned()],
    };
    let (desktop, runner) = fake_desktop(config, Vec::new());
    let denied = Action::RunCommand {
        program: "rm".to_owned(),
        args: vec!["-rf".to_owned(), "/tmp/x".to_owned()],
    };
    let (turn, authorization) = approved(&denied);
    assert!(matches!(
        desktop.execute(turn, &denied, &authorization, 2_000),
        Err(DesktopError::Denied(_))
    ));
    let allowed = Action::RunCommand {
        program: "echo".to_owned(),
        args: vec!["hola".to_owned()],
    };
    let (turn, authorization) = approved(&allowed);
    desktop
        .execute(turn, &allowed, &authorization, 2_000)
        .unwrap();
    assert_eq!(
        runner.calls(),
        vec![Call {
            program: "echo".to_owned(),
            args: vec!["hola".to_owned()],
            spawned: false,
        }]
    );
}

#[test]
fn input_actions_build_expected_commands() {
    let config = DesktopConfig {
        dry_run: false,
        allowed_commands: Vec::new(),
    };
    let (desktop, runner) = fake_desktop(config, Vec::new());
    let key = Action::KeyPress {
        key: "Control+S".to_owned(),
    };
    let (turn, auth) = approved(&key);
    desktop.execute(turn, &key, &auth, 2_000).unwrap();
    let text = Action::TypeText {
        text: "hola mundo".to_owned(),
    };
    let (turn, auth) = approved(&text);
    desktop.execute(turn, &text, &auth, 2_000).unwrap();
    let click = Action::Click { x: 10, y: 20 };
    let (turn, auth) = approved(&click);
    desktop.execute(turn, &click, &auth, 2_000).unwrap();
    let delete = Action::DeleteFile {
        path: "/tmp/x".to_owned(),
    };
    let (turn, auth) = approved(&delete);
    desktop.execute(turn, &delete, &auth, 2_000).unwrap();
    let calls = runner.calls();
    assert_eq!(calls[0].program, "wtype");
    assert_eq!(calls[0].args, ["-M", "ctrl", "-k", "s", "-m", "ctrl"]);
    assert_eq!(calls[1].args, ["--", "hola mundo"]);
    assert_eq!(calls[2].program, "hyprctl");
    assert_eq!(calls[2].args, ["dispatch", "movecursor", "10", "20"]);
    assert_eq!(calls[3].program, "ydotool");
    assert_eq!(calls[3].args, ["click", "0xC0"]);
    assert_eq!(calls[4].program, "gio");
    assert_eq!(calls[4].args, ["trash", "--", "/tmp/x"]);
}
