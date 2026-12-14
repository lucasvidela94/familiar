#![allow(
    clippy::unwrap_used,
    reason = "los tests de integración necesitan permitir unwrap; clippy.toml solo cubre cfg(test)"
)]

use familiar_core::{
    Action, ActionId, Authorization, Effect, Event, RiskTier, SessionMachine, TurnId, tier,
};
use proptest::prelude::*;
use std::collections::BTreeSet;

fn action_strategy() -> impl Strategy<Value = Action> {
    prop_oneof![
        any::<Option<String>>().prop_map(|app| Action::Observe { app }),
        "[A-Za-z ]{0,8}".prop_map(|app| Action::OpenApp { app }),
        "[A-Za-z ]{0,8}".prop_map(|title| Action::FocusWindow { title }),
        "[A-Za-z ]{0,8}".prop_map(|text| Action::TypeText { text }),
        (-20_i32..20, -20_i32..20).prop_map(|(x, y)| Action::Click { x, y }),
        "[A-Za-z+]{0,8}".prop_map(|key| Action::KeyPress { key }),
        ("[A-Za-z ]{0,8}", "[A-Za-z ]{0,8}")
            .prop_map(|(recipient, body)| Action::SendMessage { recipient, body }),
        "[A-Za-z/]{0,8}".prop_map(|path| Action::DeleteFile { path }),
        ("[a-z]{0,8}", prop::collection::vec("[a-z]{0,4}", 0..3))
            .prop_map(|(program, args)| Action::RunCommand { program, args }),
    ]
}

fn turn_strategy() -> impl Strategy<Value = TurnId> {
    (0_u64..8).prop_map(TurnId::new)
}

fn action_id_strategy() -> impl Strategy<Value = ActionId> {
    (0_u8..8).prop_map(|seed| {
        ActionId::of(&Action::KeyPress {
            key: seed.to_string(),
        })
        .unwrap()
    })
}

fn event_strategy() -> impl Strategy<Value = Event> {
    prop_oneof![
        Just(Event::Arm),
        Just(Event::Disarm),
        Just(Event::BeginListening),
        "[a-z ]{0,20}".prop_map(|text| Event::SubmitText { text }),
        (turn_strategy(), "[a-z ]{0,20}")
            .prop_map(|(turn, text)| Event::TranscriptFinal { turn, text }),
        (turn_strategy(), action_strategy(), 0_u64..50_000).prop_map(|(turn, action, now_ms)| {
            Event::PlanReady {
                turn,
                action,
                now_ms,
            }
        }),
        (turn_strategy(), action_id_strategy(), 0_u64..100_000).prop_map(
            |(turn, action_id, now_ms)| Event::Confirm {
                turn,
                action_id,
                now_ms,
            }
        ),
        (turn_strategy(), action_id_strategy())
            .prop_map(|(turn, action_id)| Event::Reject { turn, action_id }),
        Just(Event::Cancel),
        Just(Event::BargeIn),
        turn_strategy().prop_map(|turn| Event::Pause { turn }),
        (turn_strategy(), 0_u64..100_000).prop_map(|(turn, now_ms)| Event::Resume { turn, now_ms }),
        turn_strategy().prop_map(|turn| Event::ActionFinished { turn }),
        (turn_strategy(), "[a-z ]{0,16}")
            .prop_map(|(turn, message)| Event::ActionFailed { turn, message }),
        (0_u64..100_000).prop_map(|now_ms| Event::Tick { now_ms }),
    ]
}

fn effect_turn(effect: &Effect) -> TurnId {
    match effect {
        Effect::RequestPlan { turn, .. }
        | Effect::RequestConfirmation { turn, .. }
        | Effect::Execute { turn, .. }
        | Effect::CancelWork { turn }
        | Effect::PauseWork { turn }
        | Effect::ConfirmationExpired { turn, .. }
        | Effect::Rejected { turn, .. }
        | Effect::ActionFailed { turn, .. } => *turn,
    }
}

proptest! {
    #[test]
    fn approvals_are_bound_single_use_and_completed_only_after_approval(
        events in prop::collection::vec(event_strategy(), 0..80)
    ) {
        let mut machine = SessionMachine::new();
        let mut pending_confirmations = BTreeSet::new();
        let mut used_tokens = BTreeSet::new();
        let mut cancelled_turns = BTreeSet::new();
        for event in events {
            let cancels = matches!(event, Event::BargeIn | Event::Cancel);
            let active_before = machine.active_turn();
            let effects = machine.apply(event);
            for effect in effects {
                prop_assert!(
                    !cancelled_turns.contains(&effect_turn(&effect)),
                    "effect for cancelled turn: {effect:?}"
                );
                match effect {
                    Effect::RequestConfirmation {
                        turn,
                        action_id,
                        tier: request_tier,
                        expires_at_ms,
                        ..
                    } => {
                        prop_assert!(request_tier.needs_user_approval());
                        prop_assert!(pending_confirmations.insert((turn, action_id, expires_at_ms)));
                    }
                    Effect::Execute {
                        turn,
                        action,
                        authorization,
                    } => {
                        let expected_id = ActionId::of(&action).unwrap();
                        match authorization {
                            Authorization::Policy => {
                                prop_assert_eq!(tier(&action), RiskTier::ReadOnly);
                            }
                            Authorization::User(token) => {
                                prop_assert_ne!(tier(&action), RiskTier::ReadOnly);
                                prop_assert_eq!(token.action_id(), expected_id);
                                prop_assert_eq!(token.turn(), turn);
                                prop_assert!(token.issued_at_ms() <= token.expires_at_ms());
                                prop_assert!(pending_confirmations.contains(&(
                                    turn,
                                    expected_id,
                                    token.expires_at_ms()
                                )));
                                prop_assert!(used_tokens.insert((
                                    turn,
                                    expected_id,
                                    token.issued_at_ms()
                                )));
                            }
                        }
                    }
                    Effect::ConfirmationExpired { turn, action_id } => {
                        pending_confirmations.retain(|entry| {
                            entry.0 != turn || entry.1 != action_id
                        });
                    }
                    Effect::Rejected { turn, action_id } => {
                        pending_confirmations.retain(|entry| {
                            entry.0 != turn || entry.1 != action_id
                        });
                    }
                    Effect::RequestPlan { .. }
                    | Effect::CancelWork { .. }
                    | Effect::PauseWork { .. }
                    | Effect::ActionFailed { .. } => {}
                }
            }
            if cancels && let Some(turn) = active_before {
                cancelled_turns.insert(turn);
            }
        }
    }
}
