mod apply;
mod control;
pub mod types;

pub use types::{APPROVAL_TTL_MS, Effect, Event, ResumePoint, SessionSnapshot, State};

use crate::action::TurnId;
use familiar_i18n::Lang;
use types::PendingAction;

#[derive(Debug)]
pub struct SessionMachine {
    pub(crate) state: State,
    pub(crate) next_turn_id: u64,
    pub(crate) pending: Option<PendingAction>,
    pub(crate) lang: Lang,
}

impl Default for SessionMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionMachine {
    pub const fn new() -> Self {
        Self::with_lang(Lang::En)
    }

    pub const fn with_lang(lang: Lang) -> Self {
        Self {
            state: State::Idle,
            next_turn_id: 0,
            pending: None,
            lang,
        }
    }

    pub fn restore(snapshot: &SessionSnapshot) -> Self {
        let state = safe_state(&snapshot.state);
        Self {
            state,
            next_turn_id: snapshot.next_turn_id,
            pending: None,
            lang: Lang::En,
        }
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            state: safe_state(&self.state),
            next_turn_id: self.next_turn_id,
        }
    }

    pub const fn state(&self) -> &State {
        &self.state
    }

    pub const fn active_turn(&self) -> Option<TurnId> {
        self.state.turn()
    }

    pub(super) fn new_turn(&mut self) -> TurnId {
        self.next_turn_id = self.next_turn_id.saturating_add(1);
        TurnId::new(self.next_turn_id)
    }
}

fn safe_state(state: &State) -> State {
    match state {
        State::Confirming { .. }
        | State::Paused {
            resume: ResumePoint::Confirming { .. },
            ..
        } => State::Idle,
        other => other.clone(),
    }
}
