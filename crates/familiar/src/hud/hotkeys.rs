use crate::hud::engine::EngineEvent;
use crate::ipc::Request;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::mpsc::Sender;

pub(crate) struct Hotkeys {
    _manager: GlobalHotKeyManager,
}

pub(crate) fn start(sender: Sender<EngineEvent>) -> Result<Option<Hotkeys>, String> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Ok(None);
    }
    let manager = GlobalHotKeyManager::new().map_err(|error| error.to_string())?;
    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
    manager
        .register(hotkey)
        .map_err(|error| error.to_string())?;
    std::thread::spawn(move || {
        while let Ok(event) = GlobalHotKeyEvent::receiver().recv() {
            let request = match event.state {
                HotKeyState::Pressed => Request::PttStart,
                HotKeyState::Released => Request::PttStop,
            };
            crate::hud::engine::dispatch_without_reply(&sender, request);
        }
    });
    Ok(Some(Hotkeys { _manager: manager }))
}
