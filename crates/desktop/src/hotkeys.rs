#[cfg(windows)]
mod imp {
    use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
    use std::{sync::OnceLock, thread, time::Duration};
    use tauri::{AppHandle, Emitter};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VkKeyScanW},
            WindowsAndMessaging::{GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY},
        },
    };

    type Bindings = Vec<(String, String)>;
    type Request = (Bindings, Sender<Vec<String>>);

    struct Worker {
        thread: u32,
        tx: Sender<Request>,
    }

    #[derive(Default)]
    pub struct Hotkeys {
        worker: OnceLock<Worker>,
    }

    impl Hotkeys {
        pub fn set(&self, app: &AppHandle, bindings: Bindings) -> Vec<String> {
            if bindings.is_empty() && self.worker.get().is_none() {
                return Vec::new();
            }
            let worker = self.worker.get_or_init(|| start(app.clone()));
            let (reply, done) = bounded(1);
            if worker.tx.send((bindings, reply)).is_err() {
                return Vec::new();
            }
            unsafe {
                let _ = PostThreadMessageW(worker.thread, WM_APP, WPARAM(0), LPARAM(0));
            }
            done.recv_timeout(Duration::from_secs(2)).unwrap_or_default()
        }
    }

    fn start(app: AppHandle) -> Worker {
        let (tx, rx) = unbounded::<Request>();
        let (ready, started) = bounded(1);
        thread::spawn(move || unsafe { listen(app, rx, ready) });
        Worker { thread: started.recv().unwrap_or(0), tx }
    }

    unsafe fn listen(app: AppHandle, rx: Receiver<Request>, ready: Sender<u32>) {
        unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            let _ = ready.send(GetCurrentThreadId());
            let mut held: Vec<String> = Vec::new();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_HOTKEY {
                    if let Some(id) = held.get(msg.wParam.0) {
                        let _ = app.emit("hotkey", id.clone());
                    }
                } else if msg.message == WM_APP {
                    while let Ok((bindings, reply)) = rx.try_recv() {
                        for index in 0..held.len() {
                            let _ = UnregisterHotKey(None, index as i32);
                        }
                        held.clear();
                        let mut failed = Vec::new();
                        for (id, keys) in bindings {
                            let taken = parse(&keys).is_some_and(|(mods, vk)| RegisterHotKey(None, held.len() as i32, mods | MOD_NOREPEAT, vk).is_ok());
                            if taken { held.push(id) } else { failed.push(id) }
                        }
                        let _ = reply.send(failed);
                    }
                }
            }
        }
    }

    pub fn parse(keys: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
        let mut mods = HOT_KEY_MODIFIERS(0);
        let mut rest = keys;
        for (prefix, flag) in [("ctrl-", MOD_CONTROL), ("shift-", MOD_SHIFT), ("alt-", MOD_ALT)] {
            if let Some(tail) = rest.strip_prefix(prefix) {
                mods |= flag;
                rest = tail;
            }
        }
        let named = match rest {
            "up" => Some(0x26),
            "down" => Some(0x28),
            "left" => Some(0x25),
            "right" => Some(0x27),
            "space" => Some(0x20),
            "enter" => Some(0x0D),
            "tab" => Some(0x09),
            "home" => Some(0x24),
            "end" => Some(0x23),
            "pageup" => Some(0x21),
            "pagedown" => Some(0x22),
            _ => rest.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n)).map(|n| 0x6F + n),
        };
        if let Some(vk) = named {
            return Some((mods, vk));
        }
        let mut chars = rest.chars();
        let key = chars.next().filter(|_| chars.next().is_none())?;
        if key.is_ascii_alphanumeric() {
            return Some((mods, key.to_ascii_uppercase() as u32));
        }
        let scanned = unsafe { VkKeyScanW(u16::try_from(key as u32).ok()?) };
        if scanned == -1 {
            return None;
        }
        Some((mods, (scanned & 0xFF) as u32))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn hotkey_bindings_become_modifiers_and_a_key() {
            assert_eq!(parse("ctrl-shift-f9"), Some((MOD_CONTROL | MOD_SHIFT, 0x78)));
            assert_eq!(parse("f11"), Some((HOT_KEY_MODIFIERS(0), 0x7A)));
            assert_eq!(parse("ctrl-f"), Some((MOD_CONTROL, 0x46)));
            assert_eq!(parse("shift-alt-up"), Some((MOD_SHIFT | MOD_ALT, 0x26)));
            assert_eq!(parse("ctrl-1"), Some((MOD_CONTROL, 0x31)));
            assert_eq!(parse("ctrl-"), None);
            assert_eq!(parse("ctrl-nada"), None);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    #[derive(Default)]
    pub struct Hotkeys;

    impl Hotkeys {
        pub fn set(&self, _app: &tauri::AppHandle, _bindings: Vec<(String, String)>) -> Vec<String> {
            Vec::new()
        }
    }
}

pub use imp::Hotkeys;

#[tauri::command]
pub fn hotkeys_set(app: tauri::AppHandle, hotkeys: tauri::State<'_, Hotkeys>, bindings: Vec<(String, String)>) -> Vec<String> {
    hotkeys.set(&app, bindings)
}
