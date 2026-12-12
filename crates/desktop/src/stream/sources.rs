use super::*;

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceEvent {
    Monitors { monitors: Vec<Monitor> },
    MonitorsError { error: String },
    Apps { apps: Vec<App> },
    Preview { handle: isize, image: Option<String>, error: Option<String> },
}

#[derive(Serialize, Clone)]
pub struct Monitor {
    handle: isize,
    name: String,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    primary: bool,
}

#[derive(Serialize, Clone)]
pub struct App {
    name: String,
    process_ids: Vec<u32>,
    playing: bool,
}

impl From<AudioApplication> for App {
    fn from(app: AudioApplication) -> Self {
        Self { name: app.name, process_ids: app.process_ids, playing: app.playing }
    }
}

/// Lists the screens (with a still of each, 400×225 at most) and the apps playing sound,
/// as `share-sources` events, screens first (`refresh_share_sources`).
#[tauri::command]
pub fn share_sources(store: tauri::State<'_, Arc<Store>>, on_event: Channel<SourceEvent>) {
    let store = store.inner().clone();
    thread::spawn(move || {
        let send = |event: SourceEvent| {
            let _ = on_event.send(event);
        };
        match capture::list_monitors() {
            Ok(monitors) => {
                let handles: Vec<isize> = monitors.iter().map(|m| m.handle).collect();
                send(SourceEvent::Monitors {
                    monitors: monitors
                        .into_iter()
                        .map(|m| Monitor {
                            handle: m.handle,
                            name: m.name,
                            width: m.width,
                            height: m.height,
                            x: m.x,
                            y: m.y,
                            primary: m.primary,
                        })
                        .collect(),
                });
                let apps = sealscreen_engine::audio::list_audio_applications().unwrap_or_default();
                send(SourceEvent::Apps { apps: apps.into_iter().map(App::from).collect() });
                // Like the GPUI app's one picture per screen: those of screens that are
                // gone are freed.
                store.retain(|path| {
                    path.strip_prefix("share/preview-")
                        .and_then(|rest| rest.split('-').next())
                        .and_then(|handle| handle.parse::<isize>().ok())
                        .is_none_or(|handle| handles.contains(&handle))
                });
                for handle in handles {
                    let preview = screen_preview(handle).map(|png| {
                        let path = format!("share/preview-{handle}-{}.png", crate::commands::next_id());
                        store.put(path.clone(), "image/png", png);
                        // The new picture replaces the one before (a failed one keeps it).
                        let own = format!("share/preview-{handle}-");
                        store.retain(|other| other == path || !other.starts_with(&own));
                        path
                    });
                    let (path, error) = match preview {
                        Ok(path) => (Some(format!("http://telinha.localhost/{path}")), None),
                        Err(error) => (None, Some(format!("{error:#}"))),
                    };
                    send(SourceEvent::Preview { handle, image: path, error });
                }
            }
            Err(error) => send(SourceEvent::MonitorsError { error: format!("{error:#}") }),
        }
    });
}

fn screen_preview(handle: isize) -> anyhow::Result<Vec<u8>> {
    let (tx, rx) = bounded(1);
    let session = capture::start(handle, 1, tx, None)?;
    let frame = rx.recv_timeout(Duration::from_secs(3));
    session.stop()?;
    let frame = frame?;
    let pixels = image::RgbaImage::from_raw(frame.width, frame.height, bgra_to_rgba(frame.data))
        .context("quadro inválido")?;
    let preview = image::imageops::thumbnail(&pixels, 400, 225);
    Ok(crate::backdrop::png(&preview))
}
