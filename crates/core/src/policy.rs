use crate::action::{Action, ActionId, TurnId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskTier {
    ReadOnly,
    Reversible,
    HighImpact,
}

impl RiskTier {
    pub const fn needs_user_approval(self) -> bool {
        !matches!(self, Self::ReadOnly)
    }
}

pub fn tier(action: &Action) -> RiskTier {
    match action {
        Action::Observe { .. } => RiskTier::ReadOnly,
        Action::OpenApp { .. }
        | Action::FocusWindow { .. }
        | Action::TypeText { .. }
        | Action::Click { .. }
        | Action::KeyPress { .. } => RiskTier::Reversible,
        Action::SendMessage { .. } | Action::DeleteFile { .. } | Action::RunCommand { .. } => {
            RiskTier::HighImpact
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalToken {
    action_id: ActionId,
    turn: TurnId,
    issued_at_ms: u64,
    expires_at_ms: u64,
}

impl ApprovalToken {
    pub(crate) const fn issue(
        action_id: ActionId,
        turn: TurnId,
        issued_at_ms: u64,
        expires_at_ms: u64,
    ) -> Self {
        Self {
            action_id,
            turn,
            issued_at_ms,
            expires_at_ms,
        }
    }

    pub const fn action_id(&self) -> ActionId {
        self.action_id
    }

    pub const fn turn(&self) -> TurnId {
        self.turn
    }

    pub const fn issued_at_ms(&self) -> u64 {
        self.issued_at_ms
    }

    pub const fn expires_at_ms(&self) -> u64 {
        self.expires_at_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Authorization {
    Policy,
    User(ApprovalToken),
}
