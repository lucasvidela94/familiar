#![allow(
    clippy::missing_errors_doc,
    reason = "la interfaz pública es chica y los errores están descriptos en docs/architecture.md"
)]

pub mod cli;
pub mod config;
pub mod error;
pub mod hex;

pub use error::AppError;
