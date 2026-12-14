#![allow(
    clippy::unwrap_used,
    reason = "los tests de integración necesitan permitir unwrap; clippy.toml solo cubre cfg(test)"
)]

use familiar_core::{
    APPROVAL_TTL_MS, Action, ActionId, Authorization, Effect, Event, RiskTier, SessionMachine,
    State, TurnId,
};

fn open_app() -> Action {
    Action::OpenApp {
        app: "Firefox".to_owned(),
    }
}

fn start_request(machine: &mut SessionMachine, text: &str) -> TurnId {
    let effects = machine.apply(Event::SubmitText {
        text: text.to_owned(),
    });
    assert_eq!(effects.len(), 1);
    if let Some(Effect::RequestPlan { turn, .. }) = effects.first() {
        *turn
    } else {
        TurnId::new(0)
    }
}

fn confirmation_id(effects: &[Effect]) -> ActionId {
    assert!(matches!(effects, [Effect::RequestConfirmation { .. }]));
    if let Some(Effect::RequestConfirmation { action_id, .. }) = effects.first() {
        *action_id
    } else {
        ActionId::of(&Action::Observe { app: None }).unwrap()
    }
}

#[test]
fn reversible_action_requires_confirmation_and_confirm_executes_once() {
    let mut machine = SessionMachine::new();
    let turn = start_request(&mut machine, "abrí Firefox");
    let action = open_app();
    let expected_id = ActionId::of(&action).unwrap();
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: action.clone(),
        now_ms: 1_000,
    });
    assert_eq!(
        effects,
        vec![Effect::RequestConfirmation {
            turn,
            action_id: expected_id,
            tier: RiskTier::Reversible,
            preview: "Abrir Firefox".to_owned(),
            expires_at_ms: 1_000 + APPROVAL_TTL_MS,
        }]
    );
    let effects = machine.apply(Event::Confirm {
        turn,
        action_id: expected_id,
        now_ms: 1_500,
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::Execute {
            turn: effect_turn,
            action: effect_action,
            authorization: Authorization::User(token),
        }] if *effect_turn == turn
            && effect_action == &action
            && token.action_id() == expected_id
            && token.turn() == turn
            && token.issued_at_ms() == 1_500
            && token.expires_at_ms() == 1_000 + APPROVAL_TTL_MS
    ));
    assert_eq!(
        machine.apply(Event::Confirm {
            turn,
            action_id: expected_id,
            now_ms: 1_600,
        }),
        Vec::new()
    );
}

#[test]
fn readonly_action_executes_without_user_approval() {
    let mut machine = SessionMachine::new();
    let turn = start_request(&mut machine, "mirá la pantalla");
    let action = Action::Observe {
        app: Some("Nautilus".to_owned()),
    };
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: action.clone(),
        now_ms: 100,
    });
    assert_eq!(
        effects,
        vec![Effect::Execute {
            turn,
            action,
            authorization: Authorization::Policy,
        }]
    );
}

#[test]
fn expired_confirmation_does_not_execute() {
    let mut machine = SessionMachine::new();
    let turn = start_request(&mut machine, "abrí Firefox");
    let action_id = ActionId::of(&open_app()).unwrap();
    machine.apply(Event::PlanReady {
        turn,
        action: open_app(),
        now_ms: 1_000,
    });
    let effects = machine.apply(Event::Confirm {
        turn,
        action_id,
        now_ms: 1_000 + APPROVAL_TTL_MS + 1,
    });
    assert_eq!(
        effects,
        vec![Effect::ConfirmationExpired { turn, action_id }]
    );
    assert_eq!(machine.state(), &State::Idle);
}

#[test]
fn pause_keeps_pending_approval_until_resume() {
    let mut machine = SessionMachine::new();
    let turn = start_request(&mut machine, "abrí Firefox");
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: open_app(),
        now_ms: 1_000,
    });
    let action_id = confirmation_id(&effects);
    assert_eq!(
        machine.apply(Event::Pause { turn }),
        vec![Effect::PauseWork { turn }]
    );
    assert!(matches!(machine.state(), State::Paused { .. }));
    assert_eq!(
        machine.apply(Event::Resume {
            turn,
            now_ms: 2_000,
        }),
        Vec::new()
    );
    let effects = machine.apply(Event::Confirm {
        turn,
        action_id,
        now_ms: 2_500,
    });
    assert!(matches!(
        effects.as_slice(),
        [Effect::Execute {
            authorization: Authorization::User(_),
            ..
        }]
    ));
}

#[test]
fn snapshot_drops_pending_approval_across_restart() {
    let mut machine = SessionMachine::new();
    let turn = start_request(&mut machine, "abrí Firefox");
    let effects = machine.apply(Event::PlanReady {
        turn,
        action: open_app(),
        now_ms: 1_000,
    });
    let action_id = confirmation_id(&effects);
    let snapshot = machine.snapshot();
    assert_eq!(snapshot.state, State::Idle);
    let mut restored = SessionMachine::restore(&snapshot);
    assert_eq!(restored.state(), &State::Idle);
    assert_eq!(
        restored.apply(Event::Confirm {
            turn,
            action_id,
            now_ms: 1_100,
        }),
        Vec::new()
    );
}
