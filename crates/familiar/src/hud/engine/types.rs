use crate::ipc::{Request, Response};
use crate::live::LiveUpdate;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Thinking,
    Confirming,
    Acting,
    Error,
}

#[derive(Debug, Clone, Default)]
pub struct HudView {
    pub phase: Phase,
    pub partial: String,
    pub transcript: String,
    pub preview: Option<String>,
    pub tier: Option<String>,
    pub message: String,
}

pub(crate) enum EngineEvent {
    Ipc {
        request: Request,
        reply: Sender<Response>,
    },
    Worker(WorkerEvent),
}

pub(crate) enum WorkerEvent {
    Update(LiveUpdate),
    Finished(String),
    Failed(String),
}

pub(super) struct ActiveSession {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) discard: bool,
}
