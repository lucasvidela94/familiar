#![allow(
    clippy::missing_errors_doc,
    reason = "public interface is small and errors are described in docs/architecture.md"
)]

pub mod agent;
pub mod audio;
pub mod cli;
pub mod clock;
pub mod config;
pub mod error;
pub mod hex;
pub mod hud;
pub mod ipc;
pub mod listen;
pub mod live;
pub mod session;
pub mod tts;

pub use error::AppError;
