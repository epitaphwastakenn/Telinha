//! Startup auto-update: checks the release manifest, downloads a newer build next
//! to the running executable, swaps the files and relaunches.

use crossbeam_channel::{Receiver, Sender, bounded};
use sealscreen_cloud::update::{self, ReleaseManifest};
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

/// The version as people see it, "0.9.2.1" for Cargo's "0.9.2+1" (see build.rs).
pub const VERSION: &str = env!("TELINHA_VERSION");
/// Set on the relaunched process so it can announce the new version.
const UPDATED_ENV: &str = "TELINHA_UPDATED_FROM";

pub enum UpdateEvent {
    /// Nothing to install (up to date, disabled or unreachable).
    Idle,
    Downloading { version: String, fraction: f32 },
    Ready { manifest: ReleaseManifest, path: PathBuf },
    Failed(String),
}

/// Development builds (`cargo run`) and `TELINHA_NO_UPDATE=1` never self-update.
pub fn enabled() -> bool {
    !cfg!(debug_assertions) && std::env::var_os("TELINHA_NO_UPDATE").is_none()
}

fn sibling(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    exe.with_file_name(name)
}

/// Removes files left behind by the previous update. The old process may still be
/// exiting right after a restart, so deletion is retried briefly in the background.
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

/// Version this process was updated from, when it was started by the updater.
pub fn updated_from() -> Option<String> {
    let value = std::env::var(UPDATED_ENV).ok()?;
    // Children launched later (none today) must not inherit the flag.
    unsafe { std::env::remove_var(UPDATED_ENV) };
    Some(value)
}

/// Checks for an update in the background; `wake` tells the UI each time news is
/// waiting on the returned channel.
pub fn start(wake: impl Fn() + Send + 'static) -> Receiver<UpdateEvent> {
    let (tx, rx) = bounded(64);
    thread::spawn(move || {
        let event = run(&tx, &wake).unwrap_or_else(|error| UpdateEvent::Failed(format!("{error:#}")));
        let _ = tx.send(event);
        wake();
    });
    rx
}

fn run(tx: &Sender<UpdateEvent>, wake: &dyn Fn()) -> anyhow::Result<UpdateEvent> {
    if !enabled() {
        return Ok(UpdateEvent::Idle);
    }
    let Some(manifest) = update::latest_release()? else {
        return Ok(UpdateEvent::Idle);
    };
    if !update::is_newer(&manifest.version, VERSION) {
        return Ok(UpdateEvent::Idle);
    }
    let exe = std::env::current_exe()?;
    let target = sibling(&exe, ".new");
    let mut last = Instant::now();
    let result = update::download_release(&manifest, &target, |fraction| {
        if last.elapsed() >= Duration::from_millis(50) {
            last = Instant::now();
            let _ = tx.try_send(UpdateEvent::Downloading {
                version: manifest.version.clone(),
                fraction,
            });
            wake();
        }
    });
    if let Err(error) = result {
        let _ = std::fs::remove_file(&target);
        return Err(error);
    }
    Ok(UpdateEvent::Ready {
        manifest,
        path: target,
    })
}

/// Swaps the downloaded build into place and starts it. On success the caller
/// must exit immediately; on failure the running build is left untouched.
pub fn install_and_restart(new_exe: &Path) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let old = sibling(&exe, ".old");
    let _ = std::fs::remove_file(&old);
    // Windows allows renaming a running executable, just not overwriting it.
    std::fs::rename(&exe, &old)?;
    if let Err(error) = std::fs::rename(new_exe, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(error.into());
    }
    let spawned = Command::new(&exe)
        .args(std::env::args_os().skip(1))
        .env(UPDATED_ENV, VERSION)
        .spawn();
    if let Err(error) = spawned {
        let _ = std::fs::rename(&exe, new_exe);
        let _ = std::fs::rename(&old, &exe);
        return Err(error.into());
    }
    Ok(())
}

/// What the splash screen shows about the update check.
#[derive(Clone, PartialEq)]
pub enum Status {
    Checking,
    Downloading { version: String, fraction: f32 },
    Installing(String),
    Settled,
}
