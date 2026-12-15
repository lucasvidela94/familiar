mod engine;
mod hotkeys;
mod view;

use crate::config::Config;
use crate::error::AppError;
use crate::hex::client::HexClient;
use crate::ipc::{self, IpcServer, Request, Response};
use crate::session;
use familiar_i18n::{Key, Lang, tr, trf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Duration;

use engine::EngineEvent;

pub fn run() -> Result<(), AppError> {
    let config: Config = session::load_config()?;
    let lang = Lang::resolve(config.language.as_deref());
    let hex = HexClient::from_config(&config.hex)?;
    let view = Arc::new(Mutex::new(engine::HudView::default()));
    let sender = engine::spawn(hex, config, Arc::clone(&view));
    let server = IpcServer::bind_default()?;
    let ipc_sender = sender.clone();
    server.spawn(move |request| dispatch_ipc(&ipc_sender, lang, request))?;
    eprintln!(
        "{}",
        trf(
            lang,
            Key::HudIpcAt,
            &[("path", &ipc::default_endpoint_path().display().to_string())]
        )
    );
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([520.0, 170.0])
            .with_decorations(false)
            .with_always_on_top()
            .with_transparent(true)
            .with_resizable(false),
        ..Default::default()
    };
    let app_view = Arc::clone(&view);
    let app_sender = sender.clone();
    eframe::run_native(
        "familiar",
        options,
        Box::new(move |_cc| {
            let hotkeys = match hotkeys::start(app_sender.clone()) {
                Ok(hotkeys) => hotkeys,
                Err(error) => {
                    eprintln!("hotkeys: {error}");
                    None
                }
            };
            Ok(Box::new(view::HudApp::new(
                app_view, app_sender, hotkeys, lang,
            )))
        }),
    )
    .map_err(|error| AppError::Protocol(format!("HUD: {error}")))?;
    drop(server);
    Ok(())
}

fn dispatch_ipc(sender: &mpsc::Sender<EngineEvent>, lang: Lang, request: Request) -> Response {
    let (reply_tx, reply_rx) = mpsc::channel();
    if sender
        .send(EngineEvent::Ipc {
            request,
            reply: reply_tx,
        })
        .is_err()
    {
        return Response::error(tr(lang, Key::HudEngineUnavailable));
    }
    reply_rx
        .recv_timeout(Duration::from_secs(30))
        .unwrap_or_else(|_| Response::error(tr(lang, Key::HudEngineTimeout)))
}
