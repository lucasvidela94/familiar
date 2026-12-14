#![allow(
    clippy::missing_errors_doc,
    reason = "la interfaz pública es chica y los errores están descriptos en docs/architecture.md"
)]
#![allow(
    clippy::must_use_candidate,
    reason = "las funciones puras de policy y preview no justifican atributos por cada llamador"
)]

pub mod action;
pub mod machine;
pub mod policy;
pub mod preview;

pub use action::{Action, ActionError, ActionId, TurnId};
pub use machine::{
    APPROVAL_TTL_MS, Effect, Event, ResumePoint, SessionMachine, SessionSnapshot, State,
};
pub use policy::{ApprovalToken, Authorization, RiskTier, tier};
pub use preview::preview;
