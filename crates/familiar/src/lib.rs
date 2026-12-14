#![allow(
    clippy::missing_errors_doc,
    reason = "la interfaz pública es chica y los errores están descriptos en docs/architecture.md"
)]

pub mod agent;
pub mod audio;
pub mod cli;
pub mod clock;
pub mod config;
pub mod error;
pub mod hex;
pub mod listen;
pub mod live;
pub mod session;

pub use error::AppError;
