mod actions;
mod listening;
mod types;

use types::ActiveSession;
pub(crate) use types::{EngineEvent, HudView, Phase};

use crate::config::Config;
use crate::hex::client::HexClient;
use crate::ipc::{Request, Response};
use crate::tts::Speaker;
use familiar_core::{SessionMachine, State};
use familiar_desktop::Desktop;
use familiar_i18n::{Key, Lang, tr};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

struct Engine {
    lang: Lang,
    speaker: Speaker,
    machine: SessionMachine,
    active: Option<ActiveSession>,
    hex: HexClient,
    config: Config,
    desktop: Desktop,
    view: Arc<Mutex<HudView>>,
    sender: Sender<EngineEvent>,
}

pub(crate) fn spawn(
    hex: HexClient,
    config: Config,
    view: Arc<Mutex<HudView>>,
) -> Sender<EngineEvent> {
    let (sender, receiver) = mpsc::channel();
    let engine_sender = sender.clone();
    let lang = Lang::resolve(config.language.as_deref());
    thread::spawn(move || {
        let desktop = Desktop::new(config.desktop.clone(), lang);
        let speaker = Speaker::new(config.tts.clone());
        let mut engine = Engine {
            lang,
            speaker,
            machine: SessionMachine::with_lang(lang),
            active: None,
            hex,
            config,
            desktop,
            view,
            sender: engine_sender,
        };
        while let Ok(event) = receiver.recv() {
            match event {
                EngineEvent::Ipc { request, reply } => {
                    let response = engine.handle_request(&request);
                    let _ = reply.send(response);
                }
                EngineEvent::Worker(worker) => engine.handle_worker(worker),
            }
        }
    });
    sender
}

pub(crate) fn dispatch_without_reply(sender: &Sender<EngineEvent>, request: Request) {
    let (reply, _receiver) = mpsc::channel();
    let _ = sender.send(EngineEvent::Ipc { request, reply });
}

impl Engine {
    fn handle_request(&mut self, request: &Request) -> Response {
        if matches!(
            request,
            Request::PttStart
                | Request::PttStop
                | Request::Confirm
                | Request::Reject
                | Request::Cancel
        ) {
            self.speaker.stop();
        }
        match request {
            Request::PttStart => self.start_listening(),
            Request::PttStop => self.stop_listening(),
            Request::PttToggle => {
                if self.active.is_some() {
                    self.stop_listening()
                } else {
                    self.start_listening()
                }
            }
            Request::Confirm => self.confirm(),
            Request::Reject => self.reject(),
            Request::Cancel => self.cancel(),
            Request::Status => self.status(),
        }
    }

    fn status(&self) -> Response {
        let state = match self.machine.state() {
            State::Idle => "idle",
            State::Armed => "armed",
            State::Listening { .. } => "listening",
            State::Thinking { .. } => "thinking",
            State::Acting { .. } => "acting",
            State::Confirming { .. } => "confirming",
            State::Paused { .. } => "paused",
        };
        let message = if self.active.is_some() {
            tr(self.lang, Key::HudRecording)
        } else {
            tr(self.lang, Key::HudIdle)
        };
        Response::ok(state, message)
    }

    fn fail(&self, message: impl Into<String>) {
        self.update(|view| {
            view.phase = Phase::Error;
            view.preview = None;
            view.tier = None;
            view.message = message.into();
        });
    }

    fn set_idle(&self, message: impl Into<String>) {
        self.update(|view| {
            view.phase = Phase::Idle;
            view.partial.clear();
            view.preview = None;
            view.tier = None;
            view.message = message.into();
        });
    }

    fn update(&self, apply: impl FnOnce(&mut HudView)) {
        let mut guard = match self.view.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        apply(&mut guard);
    }
}
