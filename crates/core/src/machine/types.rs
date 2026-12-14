use crate::action::{Action, ActionId, TurnId};
use crate::policy::{Authorization, RiskTier};
use serde::{Deserialize, Serialize};

pub const APPROVAL_TTL_MS: u64 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResumePoint {
    Thinking,
    Acting,
    Confirming {
        action_id: ActionId,
        expires_at_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum State {
    Idle,
    Armed,
    Listening {
        turn: TurnId,
    },
    Thinking {
        turn: TurnId,
    },
    Acting {
        turn: TurnId,
    },
    Confirming {
        turn: TurnId,
        action_id: ActionId,
        expires_at_ms: u64,
    },
    Paused {
        turn: TurnId,
        resume: ResumePoint,
    },
}

impl State {
    pub const fn turn(&self) -> Option<TurnId> {
        match self {
            Self::Listening { turn }
            | Self::Thinking { turn }
            | Self::Acting { turn }
            | Self::Confirming { turn, .. }
            | Self::Paused { turn, .. } => Some(*turn),
            Self::Idle | Self::Armed => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Arm,
    Disarm,
    BeginListening,
    SubmitText {
        text: String,
    },
    TranscriptFinal {
        turn: TurnId,
        text: String,
    },
    PlanReady {
        turn: TurnId,
        action: Action,
        now_ms: u64,
    },
    Confirm {
        turn: TurnId,
        action_id: ActionId,
        now_ms: u64,
    },
    Reject {
        turn: TurnId,
        action_id: ActionId,
    },
    Cancel,
    BargeIn,
    Pause {
        turn: TurnId,
    },
    Resume {
        turn: TurnId,
        now_ms: u64,
    },
    ActionFinished {
        turn: TurnId,
    },
    ActionFailed {
        turn: TurnId,
        message: String,
    },
    Tick {
        now_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Effect {
    RequestPlan {
        turn: TurnId,
        transcript: String,
    },
    RequestConfirmation {
        turn: TurnId,
        action_id: ActionId,
        tier: RiskTier,
        preview: String,
        expires_at_ms: u64,
    },
    Execute {
        turn: TurnId,
        action: Action,
        authorization: Authorization,
    },
    CancelWork {
        turn: TurnId,
    },
    PauseWork {
        turn: TurnId,
    },
    ConfirmationExpired {
        turn: TurnId,
        action_id: ActionId,
    },
    Rejected {
        turn: TurnId,
        action_id: ActionId,
    },
    ActionFailed {
        turn: TurnId,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub state: State,
    pub next_turn_id: u64,
}

#[derive(Debug)]
pub(crate) struct PendingAction {
    pub(crate) turn: TurnId,
    pub(crate) action: Action,
    pub(crate) action_id: ActionId,
    pub(crate) expires_at_ms: u64,
}
