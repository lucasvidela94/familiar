use super::types::{PendingAction, State};
use super::{Effect, Event, SessionMachine};
use crate::action::{Action, ActionId, TurnId};
use crate::policy::{self, ApprovalToken, Authorization};

impl SessionMachine {
    pub fn apply(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Arm => {
                if matches!(self.state, State::Idle) {
                    self.state = State::Armed;
                }
                Vec::new()
            }
            Event::Disarm => {
                if matches!(self.state, State::Armed) {
                    self.state = State::Idle;
                }
                Vec::new()
            }
            Event::BeginListening => {
                if matches!(self.state, State::Idle | State::Armed) {
                    let turn = self.new_turn();
                    self.state = State::Listening { turn };
                }
                Vec::new()
            }
            Event::SubmitText { text } => self.submit_text(text),
            Event::TranscriptFinal { turn, text } => self.transcript_final(turn, text),
            Event::PlanReady {
                turn,
                action,
                now_ms,
            } => self.plan_ready(turn, action, now_ms),
            Event::Confirm {
                turn,
                action_id,
                now_ms,
            } => self.confirm(turn, action_id, now_ms),
            Event::Reject { turn, action_id } => self.reject(turn, action_id),
            Event::Cancel | Event::BargeIn => self.cancel(),
            Event::Pause { turn } => self.pause(turn),
            Event::Resume { turn, now_ms } => self.resume(turn, now_ms),
            Event::ActionFinished { turn } => self.action_finished(turn),
            Event::ActionFailed { turn, message } => self.action_failed(turn, message),
            Event::Tick { now_ms } => self.tick(now_ms),
        }
    }

    fn submit_text(&mut self, text: String) -> Vec<Effect> {
        if matches!(self.state, State::Idle | State::Armed) {
            let turn = self.new_turn();
            self.state = State::Thinking { turn };
            vec![Effect::RequestPlan {
                turn,
                transcript: text,
            }]
        } else {
            Vec::new()
        }
    }

    fn transcript_final(&mut self, turn: TurnId, text: String) -> Vec<Effect> {
        let matches_turn = matches!(
            &self.state,
            State::Listening { turn: current } if *current == turn
        );
        if !matches_turn {
            return Vec::new();
        }
        self.state = State::Thinking { turn };
        vec![Effect::RequestPlan {
            turn,
            transcript: text,
        }]
    }

    fn plan_ready(&mut self, turn: TurnId, action: Action, now_ms: u64) -> Vec<Effect> {
        let matches_turn = matches!(
            &self.state,
            State::Thinking { turn: current } if *current == turn
        );
        if !matches_turn {
            return Vec::new();
        }
        let action_id = match ActionId::of(&action) {
            Ok(id) => id,
            Err(error) => {
                self.state = State::Idle;
                return vec![Effect::ActionFailed {
                    turn,
                    message: error.to_string(),
                }];
            }
        };
        let action_tier = policy::tier(&action);
        if !action_tier.needs_user_approval() {
            self.pending = None;
            self.state = State::Acting { turn };
            return vec![Effect::Execute {
                turn,
                action,
                authorization: Authorization::Policy,
            }];
        }
        let expires_at_ms = now_ms.saturating_add(super::APPROVAL_TTL_MS);
        let rendered = crate::preview::preview(self.lang, &action);
        self.pending = Some(PendingAction {
            turn,
            action,
            action_id,
            expires_at_ms,
        });
        self.state = State::Confirming {
            turn,
            action_id,
            expires_at_ms,
        };
        vec![Effect::RequestConfirmation {
            turn,
            action_id,
            tier: action_tier,
            preview: rendered,
            expires_at_ms,
        }]
    }

    fn confirm(&mut self, turn: TurnId, action_id: ActionId, now_ms: u64) -> Vec<Effect> {
        let expires_at_ms = match &self.state {
            State::Confirming {
                turn: current_turn,
                action_id: current_action,
                expires_at_ms,
            } if *current_turn == turn && *current_action == action_id => *expires_at_ms,
            _ => return Vec::new(),
        };
        let Some(pending) = self.pending.take() else {
            self.state = State::Idle;
            return vec![Effect::ConfirmationExpired { turn, action_id }];
        };
        if pending.turn != turn
            || pending.action_id != action_id
            || pending.expires_at_ms != expires_at_ms
        {
            self.pending = Some(pending);
            return Vec::new();
        }
        if now_ms > expires_at_ms {
            self.state = State::Idle;
            return vec![Effect::ConfirmationExpired { turn, action_id }];
        }
        let token = ApprovalToken::issue(action_id, turn, now_ms, pending.expires_at_ms);
        self.state = State::Acting { turn };
        vec![Effect::Execute {
            turn,
            action: pending.action,
            authorization: Authorization::User(token),
        }]
    }

    fn reject(&mut self, turn: TurnId, action_id: ActionId) -> Vec<Effect> {
        let matches_pending = matches!(
            &self.state,
            State::Confirming {
                turn: current_turn,
                action_id: current_action,
                ..
            } if *current_turn == turn && *current_action == action_id
        );
        if matches_pending {
            self.pending = None;
            self.state = State::Idle;
            vec![Effect::Rejected { turn, action_id }]
        } else {
            Vec::new()
        }
    }
}
