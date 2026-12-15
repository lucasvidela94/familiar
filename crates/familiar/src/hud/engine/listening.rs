use super::Engine;
use super::actions::tier_label;
use super::types::{ActiveSession, EngineEvent, Phase, WorkerEvent};
use crate::agent::AgentClient;
use crate::clock;
use crate::ipc::Response;
use crate::live::{self, LiveUpdate};
use familiar_core::{Effect, Event, State};
use familiar_i18n::{Key, tr, trf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

impl Engine {
    pub(super) fn start_listening(&mut self) -> Response {
        if self.active.is_some() {
            return Response::error(tr(self.lang, Key::HudAlreadyListening));
        }
        if !matches!(self.machine.state(), State::Idle | State::Armed) {
            return Response::error(tr(self.lang, Key::HudPendingAction));
        }
        self.machine.apply(Event::BeginListening);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let hex = self.hex.clone();
        let sender = self.sender.clone();
        let update_sender = sender.clone();
        let spawned = thread::Builder::new()
            .name("familiar-live".to_owned())
            .spawn(move || {
                let result = live::record(&hex, &worker_stop, None, move |update| {
                    let _ = update_sender.send(EngineEvent::Worker(WorkerEvent::Update(update)));
                    Ok(())
                });
                let event = match result {
                    Ok(text) => WorkerEvent::Finished(text),
                    Err(error) => WorkerEvent::Failed(error.to_string()),
                };
                let _ = sender.send(EngineEvent::Worker(event));
            });
        match spawned {
            Ok(_) => {
                self.active = Some(ActiveSession {
                    stop,
                    discard: false,
                });
                self.update(|view| {
                    view.phase = Phase::Listening;
                    view.partial.clear();
                    view.transcript.clear();
                    view.preview = None;
                    view.tier = None;
                    "listening…".clone_into(&mut view.message);
                });
                Response::ok("listening", tr(self.lang, Key::HudRecording))
            }
            Err(error) => {
                let _ = self.machine.apply(Event::Cancel);
                Response::error(trf(
                    self.lang,
                    Key::HudStartCaptureFailed,
                    &[("error", &error.to_string())],
                ))
            }
        }
    }

    pub(super) fn stop_listening(&mut self) -> Response {
        let stop = self.active.as_ref().map(|active| Arc::clone(&active.stop));
        let Some(stop) = stop else {
            return Response::error(tr(self.lang, Key::HudNotListening));
        };
        stop.store(true, Ordering::SeqCst);
        self.update(|view| {
            view.phase = Phase::Thinking;
            "transcribing…".clone_into(&mut view.message);
        });
        Response::ok("finishing", tr(self.lang, Key::HudTranscribingMessage))
    }

    pub(super) fn handle_worker(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::Update(LiveUpdate::Partial(text)) => self.update(|view| {
                view.phase = Phase::Listening;
                view.partial = text;
            }),
            WorkerEvent::Update(LiveUpdate::Segment(text)) => self.update(|view| {
                view.transcript = text;
                view.partial.clear();
            }),
            WorkerEvent::Finished(text) => {
                let discard = self.active.take().is_some_and(|active| active.discard);
                if discard {
                    let _ = self.machine.apply(Event::Cancel);
                    self.set_idle(tr(self.lang, Key::HudCancelled));
                } else {
                    self.on_transcript(&text);
                }
            }
            WorkerEvent::Failed(message) => {
                self.active.take();
                let _ = self.machine.apply(Event::Cancel);
                self.fail(message);
            }
        }
    }

    fn on_transcript(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            let _ = self.machine.apply(Event::Cancel);
            self.set_idle("no text");
            return;
        }
        let Some(turn) = self.machine.active_turn() else {
            self.set_idle("no active turn");
            return;
        };
        let effects = self.machine.apply(Event::TranscriptFinal {
            turn,
            text: trimmed.to_owned(),
        });
        let requests_plan = effects
            .iter()
            .any(|effect| matches!(effect, Effect::RequestPlan { .. }));
        if !requests_plan {
            return;
        }
        self.update(|view| {
            view.phase = Phase::Thinking;
            view.partial.clear();
            "thinking…".clone_into(&mut view.message);
        });
        let agent = match AgentClient::from_config(&self.config.agent) {
            Ok(agent) => agent,
            Err(error) => {
                let _ = self.machine.apply(Event::Cancel);
                self.fail(trf(
                    self.lang,
                    Key::HudAgentError,
                    &[("error", &error.to_string())],
                ));
                return;
            }
        };
        match agent.propose(trimmed) {
            Ok(action) => {
                let effects = self.machine.apply(Event::PlanReady {
                    turn,
                    action,
                    now_ms: clock::now_ms(),
                });
                self.handle_plan_effects(effects);
            }
            Err(error) => {
                let _ = self.machine.apply(Event::Cancel);
                self.fail(trf(
                    self.lang,
                    Key::HudAgentError,
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    fn handle_plan_effects(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::RequestConfirmation { tier, preview, .. } => {
                    self.speaker.speak(&preview);
                    self.update(|view| {
                        view.phase = Phase::Confirming;
                        view.preview = Some(preview);
                        view.tier = Some(tier_label(self.lang, tier).to_owned());
                        tr(self.lang, Key::HudConfirmPrompt).clone_into(&mut view.message);
                    });
                }
                Effect::Execute {
                    turn,
                    action,
                    authorization,
                } => {
                    let _ = self.run_execution(turn, &action, &authorization);
                }
                Effect::ActionFailed { message, .. } => self.fail(message),
                _ => {}
            }
        }
    }
}
