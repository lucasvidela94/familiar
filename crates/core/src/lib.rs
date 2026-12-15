#![allow(
    clippy::missing_errors_doc,
    reason = "public interface is small and errors are described in docs/architecture.md"
)]
#![allow(
    clippy::must_use_candidate,
    reason = "pure policy and preview functions do not justify attributes on every caller"
)]

pub mod action;
pub mod machine;
pub mod policy;
pub mod preview;

pub use action::{Action, ActionError, ActionId, TurnId};
pub use familiar_i18n::Lang;
pub use machine::{
    APPROVAL_TTL_MS, Effect, Event, ResumePoint, SessionMachine, SessionSnapshot, State,
};
pub use policy::{ApprovalToken, Authorization, RiskTier, tier};
pub use preview::preview;
