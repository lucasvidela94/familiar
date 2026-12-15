use super::engine::{self, EngineEvent, HudView, Phase};
use super::hotkeys::Hotkeys;
use crate::ipc::Request;
use eframe::egui::{self, Color32, RichText};
use familiar_i18n::{Key, Lang, tr};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PAPER: Color32 = Color32::from_rgb(242, 242, 239);
const ASH: Color32 = Color32::from_rgb(183, 177, 177);

pub struct HudApp {
    view: Arc<Mutex<HudView>>,
    sender: Sender<EngineEvent>,
    _hotkeys: Option<Hotkeys>,
    lang: Lang,
}

impl HudApp {
    pub(crate) fn new(
        view: Arc<Mutex<HudView>>,
        sender: Sender<EngineEvent>,
        hotkeys: Option<Hotkeys>,
        lang: Lang,
    ) -> Self {
        Self {
            view,
            sender,
            _hotkeys: hotkeys,
            lang,
        }
    }

    fn snapshot(&self) -> HudView {
        match self.view.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn send(&self, request: Request) {
        engine::dispatch_without_reply(&self.sender, request);
    }
}

impl eframe::App for HudApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(50));
        let view = self.snapshot();
        let panel = egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(11, 12, 14, 235))
            .inner_margin(14.0)
            .corner_radius(18.0);
        egui::CentralPanel::default().frame(panel).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("familiar").color(PAPER).size(20.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(phase_label(self.lang, view.phase)).color(ASH));
                });
            });
            if !view.partial.is_empty() {
                ui.label(
                    RichText::new(format!("… {}", view.partial))
                        .color(ASH)
                        .italics(),
                );
            }
            if !view.transcript.is_empty() {
                ui.label(RichText::new(format!("“{}”", view.transcript)).color(PAPER));
            }
            if let Some(preview) = &view.preview {
                ui.separator();
                ui.label(RichText::new(preview).color(PAPER).strong());
                if let Some(tier) = &view.tier {
                    ui.label(RichText::new(tier).color(ASH));
                }
                ui.horizontal(|ui| {
                    if ui.button(tr(self.lang, Key::HudConfirm)).clicked() {
                        self.send(Request::Confirm);
                    }
                    if ui.button(tr(self.lang, Key::HudReject)).clicked() {
                        self.send(Request::Reject);
                    }
                });
            }
            if !view.message.is_empty() {
                ui.label(RichText::new(&view.message).color(ASH));
            }
            ui.horizontal(|ui| {
                let talk = match view.phase {
                    Phase::Idle | Phase::Error => {
                        Some((Request::PttStart, tr(self.lang, Key::HudTalk)))
                    }
                    Phase::Listening => Some((Request::PttStop, tr(self.lang, Key::HudStop))),
                    _ => None,
                };
                if let Some((request, label)) = talk
                    && ui.button(label).clicked()
                {
                    self.send(request);
                }
                if ui.button(tr(self.lang, Key::HudCancel)).clicked() {
                    self.send(Request::Cancel);
                }
            });
        });
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.send(Request::Cancel);
        }
    }
}

fn phase_label(lang: Lang, phase: Phase) -> &'static str {
    match phase {
        Phase::Idle => tr(lang, Key::PhaseIdle),
        Phase::Listening => tr(lang, Key::PhaseListening),
        Phase::Thinking => tr(lang, Key::PhaseThinking),
        Phase::Confirming => tr(lang, Key::PhaseConfirming),
        Phase::Acting => tr(lang, Key::PhaseActing),
        Phase::Error => tr(lang, Key::PhaseError),
    }
}
