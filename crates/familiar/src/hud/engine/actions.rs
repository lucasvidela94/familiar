use super::Engine;
use super::types::Phase;
use crate::clock;
use crate::ipc::Response;
use familiar_core::{Action, Authorization, Effect, Event, RiskTier, State, TurnId};
use familiar_desktop::Outcome;
use familiar_i18n::{Key, Lang, tr, trf};

impl Engine {
    pub(super) fn confirm(&mut self) -> Response {
        let pending = match self.machine.state() {
            State::Confirming {
                turn, action_id, ..
            } => Some((*turn, *action_id)),
            _ => None,
        };
        let Some((turn, action_id)) = pending else {
            return Response::error(tr(self.lang, Key::HudNoPendingAction));
        };
        let effects = self.machine.apply(Event::Confirm {
            turn,
            action_id,
            now_ms: clock::now_ms(),
        });
        if effects.is_empty() {
            return Response::error(tr(self.lang, Key::HudConfirmNotPending));
        }
        for effect in effects {
            match effect {
                Effect::Execute {
                    turn,
                    action,
                    authorization,
                } => {
                    return match self.run_execution(turn, &action, &authorization) {
                        Ok(summary) => Response::ok("completed", summary),
                        Err(message) => Response::error(message),
                    };
                }
                Effect::ConfirmationExpired { .. } => {
                    self.set_idle(tr(self.lang, Key::HudConfirmationExpired));
                    return Response::error(tr(self.lang, Key::HudConfirmExpiredShort));
                }
                _ => {}
            }
        }
        Response::error(tr(self.lang, Key::HudNoExecutionEffect))
    }

    pub(super) fn reject(&mut self) -> Response {
        let pending = match self.machine.state() {
            State::Confirming {
                turn, action_id, ..
            } => Some((*turn, *action_id)),
            _ => None,
        };
        let Some((turn, action_id)) = pending else {
            return Response::error(tr(self.lang, Key::HudNoPendingAction));
        };
        let _ = self.machine.apply(Event::Reject { turn, action_id });
        self.set_idle(tr(self.lang, Key::HudActionRejected));
        Response::ok("idle", "rechazada")
    }

    pub(super) fn cancel(&mut self) -> Response {
        if let Some(active) = self.active.as_mut() {
            active.discard = true;
            active.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let _ = self.machine.apply(Event::Cancel);
        self.set_idle(tr(self.lang, Key::HudCancelled));
        Response::ok("idle", "cancelado")
    }

    pub(super) fn run_execution(
        &mut self,
        turn: TurnId,
        action: &Action,
        authorization: &Authorization,
    ) -> Result<String, String> {
        self.update(|view| {
            view.phase = Phase::Acting;
            view.preview = None;
            view.tier = None;
            "running…".clone_into(&mut view.message);
        });
        match self
            .desktop
            .execute(turn, action, authorization, clock::now_ms())
        {
            Ok(Outcome::Completed { summary } | Outcome::DryRun { summary }) => {
                let _ = self.machine.apply(Event::ActionFinished { turn });
                self.speaker.speak(&summary);
                self.set_idle(trf(self.lang, Key::OkWith, &[("summary", &summary)]));
                Ok(summary)
            }
            Err(error) => {
                let message = trf(self.lang, Key::ErrorWith, &[("error", &error.to_string())]);
                let _ = self.machine.apply(Event::ActionFailed {
                    turn,
                    message: error.to_string(),
                });
                self.update(|view| {
                    view.phase = Phase::Error;
                    view.preview = None;
                    view.tier = None;
                    view.message.clone_from(&message);
                });
                Err(message)
            }
        }
    }
}

pub(super) fn tier_label(lang: Lang, tier: RiskTier) -> &'static str {
    match tier {
        RiskTier::ReadOnly => tr(lang, Key::TierReadOnly),
        RiskTier::Reversible => tr(lang, Key::TierReversible),
        RiskTier::HighImpact => tr(lang, Key::TierHighImpact),
    }
}
