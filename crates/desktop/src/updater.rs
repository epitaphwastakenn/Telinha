//! Startup auto-update, as the GPUI app's (`crates/app/src/updater.rs`), on the same
//! release manifest: checks it, downloads a newer build next to the running executable,
//! swaps the files and relaunches. A GPUI build updates onto this one the same way.

use serde::Serialize;
use tauri::{AppHandle, ipc::Channel};

/// The version as people see it, "0.9.2.1" for Cargo's "0.9.2+1" (see build.rs).
pub const VERSION: &str = env!("TELINHA_VERSION");
/// Set on the relaunched process so it can announce the new version.
#[cfg(desktop)]
const UPDATED_ENV: &str = "TELINHA_UPDATED_FROM";

/// What the splash shows of the update check.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpdateEvent {
    /// Nothing to install (up to date, disabled or unreachable).
    Idle,
    #[cfg_attr(desktop, allow(dead_code))]
    Available { version: String, notes: String },
    Downloading { version: String, fraction: f32 },
    /// The new build is starting; this one is about to close.
    Installing { version: String },
    Failed { error: String },
}

/// The version this process was updated from, when the updater started it (read once at
/// startup: children must not inherit the flag).
static UPDATED_FROM: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// Takes the updater's flag and clears what the last update left behind. Call first thing.
pub fn startup() {
    #[cfg(desktop)]
    {
        let from = std::env::var(UPDATED_ENV).ok();
        unsafe { std::env::remove_var(UPDATED_ENV) };
        let _ = UPDATED_FROM.set(from);
        desktop::cleanup();
    }
    #[cfg(mobile)]
    let _ = UPDATED_FROM.set(None);
}

/// The version the updater came from, for "what's new".
#[tauri::command]
pub fn updated_from() -> Option<String> {
    UPDATED_FROM.get().cloned().flatten()
}

/// Checks for a newer release in the background and, when there is one, installs it and
/// restarts; `on_event` hears how it goes. Phones update another way: nothing there.
#[tauri::command]
pub fn update_check(app: AppHandle, on_event: Channel<UpdateEvent>) {
    #[cfg(desktop)]
    std::thread::spawn(move || desktop::check(app, on_event));
    #[cfg(mobile)]
    std::thread::spawn(move || mobile::check(app, on_event));
}

#[tauri::command]
pub fn update_install(app: AppHandle, on_event: Channel<UpdateEvent>) {
    #[cfg(mobile)]
    std::thread::spawn(move || mobile::install(app, on_event));
    #[cfg(desktop)]
    {
        let _ = app;
        let _ = on_event.send(UpdateEvent::Idle);
    }
}

#[cfg(mobile)]
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("telinha-update")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                app.manage(mobile::Installer(api.register_android_plugin("app.telinha.desktop", "UpdatePlugin")?));
            }
            let _ = (&app, &api);
            Ok(())
        })
        .build()
}

#[cfg(mobile)]
mod mobile {
    use super::{UpdateEvent, VERSION};
    use sealscreen_cloud::update::{self, Platform, ReleaseManifest};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Manager, ipc::Channel};

    #[cfg(target_os = "android")]
    pub struct Installer(pub tauri::plugin::PluginHandle<tauri::Wry>);

    fn enabled() -> bool {
        !cfg!(debug_assertions)
    }

    fn package(app: &AppHandle) -> anyhow::Result<PathBuf> {
        let dir = app.path().app_cache_dir()?;
        std::fs::create_dir_all(&dir)?;
        Ok(dir.join("Telinha-update.apk"))
    }

    fn newer() -> anyhow::Result<Option<ReleaseManifest>> {
        if !enabled() {
            return Ok(None);
        }
        Ok(update::latest_for(Platform::Android)?.filter(|manifest| update::is_newer(&manifest.version, VERSION)))
    }

    pub fn check(app: AppHandle, on_event: Channel<UpdateEvent>) {
        let _ = on_event.send(UpdateEvent::Idle);
        match newer() {
            Ok(Some(manifest)) => {
                let _ = on_event.send(UpdateEvent::Available { version: manifest.version, notes: manifest.notes });
            }
            Ok(None) => {
                if let Ok(path) = package(&app) {
                    let _ = std::fs::remove_file(path);
                }
            }
            Err(_) => {}
        }
    }

    fn open(app: &AppHandle, path: &std::path::Path) -> anyhow::Result<()> {
        #[cfg(target_os = "android")]
        app.state::<Installer>().0.run_mobile_plugin::<()>("install", serde_json::json!({ "path": path.to_string_lossy() }))?;
        #[cfg(not(target_os = "android"))]
        {
            let _ = (app, path);
            anyhow::bail!("este aparelho não instala atualizações por aqui");
        }
        Ok(())
    }

    fn run(app: &AppHandle, on_event: &Channel<UpdateEvent>) -> anyhow::Result<Option<String>> {
        let Some(manifest) = newer()? else { return Ok(None) };
        let target = package(app)?;
        let mut last = Instant::now();
        let result = update::download_for(Platform::Android, &manifest, &target, |fraction| {
            if last.elapsed() >= Duration::from_millis(80) {
                last = Instant::now();
                let _ = on_event.send(UpdateEvent::Downloading { version: manifest.version.clone(), fraction });
            }
        });
        if let Err(error) = result {
            let _ = std::fs::remove_file(&target);
            return Err(error);
        }
        open(app, &target)?;
        Ok(Some(manifest.version))
    }

    pub fn install(app: AppHandle, on_event: Channel<UpdateEvent>) {
        let event = match run(&app, &on_event) {
            Ok(Some(version)) => UpdateEvent::Installing { version },
            Ok(None) => UpdateEvent::Idle,
            Err(error) => UpdateEvent::Failed { error: format!("{error:#}") },
        };
        let _ = on_event.send(event);
    }
}

#[cfg(desktop)]
mod desktop {
    use super::{UPDATED_ENV, UpdateEvent, VERSION};
    use sealscreen_cloud::update;
    use std::{
        path::{Path, PathBuf},
        process::Command,
        thread,
        time::{Duration, Instant},
    };
    use tauri::{AppHandle, ipc::Channel};

    /// Development builds and `TELINHA_NO_UPDATE=1` never self-update.
    fn enabled() -> bool {
        !cfg!(debug_assertions) && std::env::var_os("TELINHA_NO_UPDATE").is_none()
    }

    fn sibling(exe: &Path, suffix: &str) -> PathBuf {
        let mut name = exe.file_name().unwrap_or_default().to_os_string();
        name.push(suffix);
        exe.with_file_name(name)
    }

    /// Removes what the previous update left behind. The old process may still be exiting
    /// right after a restart, so deletion is retried briefly in the background.
    pub fn cleanup() {
        let Ok(exe) = std::env::current_exe() else { return };
        thread::spawn(move || {
            for _ in 0..20 {
                // ".new" is left alone: this process may be downloading into it right now.
                let old = sibling(&exe, ".old");
                if !old.exists() || std::fs::remove_file(&old).is_ok() {
                    return;
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
    }

    pub fn check(app: AppHandle, on_event: Channel<UpdateEvent>) {
        let event = match run(&on_event) {
            Ok(Some((version, path))) => {
                let _ = on_event.send(UpdateEvent::Installing { version: version.clone() });
                use tauri::Manager;
                let hidden = app.get_webview_window("main").is_some_and(|window| !window.is_visible().unwrap_or(true));
                match install_and_restart(&path, hidden) {
                    // The new build is already starting; leave before it opens its window.
                    Ok(()) => {
                        app.exit(0);
                        return;
                    }
                    Err(error) => {
                        let _ = std::fs::remove_file(&path);
                        UpdateEvent::Failed { error: format!("Não foi possível instalar a versão {version}: {error}") }
                    }
                }
            }
            Ok(None) => UpdateEvent::Idle,
            Err(error) => UpdateEvent::Failed { error: format!("{error:#}") },
        };
        let _ = on_event.send(event);
    }

    /// Downloads a newer build, if any: its version and where it is.
    fn run(on_event: &Channel<UpdateEvent>) -> anyhow::Result<Option<(String, PathBuf)>> {
        if !enabled() {
            return Ok(None);
        }
        let Some(manifest) = update::latest_release()? else { return Ok(None) };
        if !update::is_newer(&manifest.version, VERSION) {
            return Ok(None);
        }
        let exe = std::env::current_exe()?;
        let target = sibling(&exe, ".new");
        let mut last = Instant::now();
        let result = update::download_release(&manifest, &target, |fraction| {
            if last.elapsed() >= Duration::from_millis(50) {
                last = Instant::now();
                let _ = on_event.send(UpdateEvent::Downloading { version: manifest.version.clone(), fraction });
            }
        });
        if let Err(error) = result {
            let _ = std::fs::remove_file(&target);
            return Err(error);
        }
        Ok(Some((manifest.version, target)))
    }

    /// Swaps the downloaded build into place and starts it. On failure the running build
    /// is left untouched.
    fn install_and_restart(new_exe: &Path, hidden: bool) -> anyhow::Result<()> {
        let exe = std::env::current_exe()?;
        let old = sibling(&exe, ".old");
        let _ = std::fs::remove_file(&old);
        // Windows allows renaming a running executable, just not overwriting it.
        std::fs::rename(&exe, &old)?;
        if let Err(error) = std::fs::rename(new_exe, &exe) {
            let _ = std::fs::rename(&old, &exe);
            return Err(error.into());
        }
        let mut command = Command::new(&exe);
        command.args(std::env::args_os().skip(1).filter(|arg| arg != "--tray")).env(UPDATED_ENV, VERSION);
        if hidden {
            command.arg("--tray");
        }
        let spawned = command.spawn();
        if let Err(error) = spawned {
            let _ = std::fs::rename(&exe, new_exe);
            let _ = std::fs::rename(&old, &exe);
            return Err(error.into());
        }
        Ok(())
    }
}
