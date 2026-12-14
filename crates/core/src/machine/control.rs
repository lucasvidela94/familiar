use super::types::{ResumePoint, State};
use super::{Effect, SessionMachine};
use crate::action::{ActionId, TurnId};

impl SessionMachine {
    pub(super) fn cancel(&mut self) -> Vec<Effect> {
        if let Some(turn) = self.state.turn() {
            self.pending = None;
            self.state = State::Idle;
            vec![Effect::CancelWork { turn }]
        } else {
            Vec::new()
        }
    }

    pub(super) fn pause(&mut self, turn: TurnId) -> Vec<Effect> {
        let resume = match &self.state {
            State::Thinking { turn: current } if *current == turn => ResumePoint::Thinking,
            State::Acting { turn: current } if *current == turn => ResumePoint::Acting,
            State::Confirming {
                turn: current,
                action_id,
                expires_at_ms,
            } if *current == turn => ResumePoint::Confirming {
                action_id: *action_id,
                expires_at_ms: *expires_at_ms,
            },
            _ => return Vec::new(),
        };
        self.state = State::Paused { turn, resume };
        vec![Effect::PauseWork { turn }]
    }

    pub(super) fn resume(&mut self, turn: TurnId, now_ms: u64) -> Vec<Effect> {
        let resume = match &self.state {
            State::Paused {
                turn: current,
                resume,
            } if *current == turn => resume.clone(),
            _ => return Vec::new(),
        };
        match resume {
            ResumePoint::Thinking => {
                self.state = State::Thinking { turn };
                Vec::new()
            }
            ResumePoint::Acting => {
                self.state = State::Acting { turn };
                Vec::new()
            }
            ResumePoint::Confirming {
                action_id,
                expires_at_ms,
            } => self.resume_confirming(turn, action_id, expires_at_ms, now_ms),
        }
    }

    fn resume_confirming(
        &mut self,
        turn: TurnId,
        action_id: ActionId,
        expires_at_ms: u64,
        now_ms: u64,
    ) -> Vec<Effect> {
        if now_ms > expires_at_ms || self.pending.is_none() {
            self.pending = None;
            self.state = State::Idle;
            vec![Effect::ConfirmationExpired { turn, action_id }]
        } else {
            self.state = State::Confirming {
                turn,
                action_id,
                expires_at_ms,
            };
            Vec::new()
        }
    }

    pub(super) fn action_finished(&mut self, turn: TurnId) -> Vec<Effect> {
        let matches_turn = matches!(
            &self.state,
            State::Acting { turn: current } if *current == turn
        );
        if matches_turn {
            self.state = State::Idle;
        }
        Vec::new()
    }

    pub(super) fn action_failed(&mut self, turn: TurnId, message: String) -> Vec<Effect> {
        let matches_turn = matches!(
            &self.state,
            State::Acting { turn: current } if *current == turn
        );
        if matches_turn {
            self.state = State::Idle;
            vec![Effect::ActionFailed { turn, message }]
        } else {
            Vec::new()
        }
    }

    pub(super) fn tick(&mut self, now_ms: u64) -> Vec<Effect> {
        let expired = match &self.state {
            State::Confirming {
                turn,
                action_id,
                expires_at_ms,
            } if now_ms > *expires_at_ms => Some((*turn, *action_id)),
            State::Paused {
                turn,
                resume:
                    ResumePoint::Confirming {
                        action_id,
                        expires_at_ms,
                    },
            } if now_ms > *expires_at_ms => Some((*turn, *action_id)),
            _ => None,
        };
        if let Some((turn, action_id)) = expired {
            self.pending = None;
            self.state = State::Idle;
            vec![Effect::ConfirmationExpired { turn, action_id }]
        } else {
            Vec::new()
        }
    }
}
