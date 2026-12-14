#![allow(
    clippy::unwrap_used,
    reason = "los tests de integración necesitan permitir unwrap; clippy.toml solo cubre cfg(test)"
)]

use familiar_core::{
    APPROVAL_TTL_MS, Action, ActionId, Effect, Event, SessionMachine, State, TurnId,
};

fn open_app() -> Action {
    Action::OpenApp {
        app: "Firefox".to_owned(),
    }
}

fn start_thinking(machine: &mut SessionMachine) -> TurnId {
    let effects = machine.apply(Event::SubmitText {
        text: "hacé algo".to_owned(),
    });
    assert_eq!(effects.len(), 1);
    if let Some(Effect::RequestPlan { turn, .. }) = effects.first() {
        *turn
    } else {
        TurnId::new(0)
    }
}

#[test]
fn late_events_from_cancelled_turn_are_ignored() {
    let mut machine = SessionMachine::new();
    let turn = start_thinking(&mut machine);
    let cancelled = machine.apply(Event::BargeIn);
    assert_eq!(cancelled, vec![Effect::CancelWork { turn }]);
    assert_eq!(
        machine.apply(Event::PlanReady {
            turn,
            action: open_app(),
            now_ms: 200,
        }),
        Vec::new()
    );
    assert_eq!(
        machine.apply(Event::TranscriptFinal {
            turn,
            text: "tarde".to_owned(),
        }),
        Vec::new()
    );
    assert_eq!(machine.state(), &State::Idle);
}

#[test]
fn reject_clears_pending_confirmation() {
    let mut machine = SessionMachine::new();
    let turn = start_thinking(&mut machine);
    let action_id = ActionId::of(&open_app()).unwrap();
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: open_app(),
        now_ms: 100,
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::RequestConfirmation { action_id: current, .. }] if *current == action_id
    ));
    let effects = machine.apply(Event::Reject { turn, action_id });
    assert_eq!(effects, vec![Effect::Rejected { turn, action_id }]);
    assert_eq!(machine.state(), &State::Idle);
}

#[test]
fn action_failure_reports_effect_and_returns_to_idle() {
    let mut machine = SessionMachine::new();
    let turn = start_thinking(&mut machine);
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: Action::Observe { app: None },
        now_ms: 100,
    });
    assert!(matches!(effects.as_slice(), [Effect::Execute { .. }]));
    let effects = machine.apply(Event::ActionFailed {
        turn,
        message: "sin permiso".to_owned(),
    });
    assert_eq!(
        effects,
        vec![Effect::ActionFailed {
            turn,
            message: "sin permiso".to_owned(),
        }]
    );
    assert_eq!(machine.state(), &State::Idle);
}

#[test]
fn tick_expires_confirmation_while_paused() {
    let mut machine = SessionMachine::new();
    let turn = start_thinking(&mut machine);
    let action_id = ActionId::of(&open_app()).unwrap();
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: open_app(),
        now_ms: 1_000,
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::RequestConfirmation { action_id: current, .. }] if *current == action_id
    ));
    machine.apply(Event::Pause { turn });
    let effects = machine.apply(Event::Tick {
        now_ms: 1_000 + APPROVAL_TTL_MS + 1,
    });
    assert_eq!(
        effects,
        vec![Effect::ConfirmationExpired { turn, action_id }]
    );
    assert_eq!(machine.state(), &State::Idle);
}

#[test]
fn listening_allocates_new_turns_monotonically() {
    let mut machine = SessionMachine::new();
    machine.apply(Event::Arm);
    machine.apply(Event::BeginListening);
    let first = machine.active_turn();
    machine.apply(Event::Cancel);
    machine.apply(Event::Disarm);
    machine.apply(Event::BeginListening);
    let second = machine.active_turn();
    assert!(first.is_some());
    assert!(second.is_some());
    assert_ne!(first, second);
}
