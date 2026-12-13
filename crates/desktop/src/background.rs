use serde::{Deserialize, Serialize};
use tauri::AppHandle;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct Duty {
    #[serde(default)]
    keep: bool,
    #[serde(default)]
    camera: bool,
    #[serde(default)]
    watching: bool,
    #[serde(default)]
    sharing: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct Status {
    #[serde(default)]
    supported: bool,
    #[serde(default)]
    unrestricted: bool,
    #[serde(default)]
    notifications: bool,
}

#[tauri::command]
pub fn background_set(app: AppHandle, duty: Duty) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return android::call::<()>(&app, "setDuty", duty);
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, duty);
        Ok(())
    }
}

#[tauri::command]
pub fn background_status(app: AppHandle) -> Status {
    #[cfg(target_os = "android")]
    return android::call(&app, "status", ()).unwrap_or_default();
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Status::default()
    }
}

#[tauri::command]
pub fn background_allow(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return android::call::<()>(&app, "allow", ());
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(())
    }
}

#[tauri::command]
pub fn background_opened(app: AppHandle) -> Option<String> {
    #[cfg(target_os = "android")]
    return android::call::<android::Taken>(&app, "takeAlert", ()).ok().and_then(|taken| taken.room);
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        None
    }
}

#[cfg(target_os = "android")]
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Projection {
    pub width: u32,
    pub height: u32,
}

#[cfg(target_os = "android")]
pub fn projection(app: &AppHandle, height: u32, fps: u32, kbps: u32) -> Result<Projection, String> {
    android::call(app, "projection", serde_json::json!({ "height": height, "fps": fps, "kbps": kbps }))
}

#[cfg(target_os = "android")]
pub fn projection_key(app: &AppHandle) {
    let _ = android::call::<()>(app, "projectionKey", ());
}

#[cfg(target_os = "android")]
pub fn projection_stop(app: &AppHandle) {
    let _ = android::call::<()>(app, "projectionStop", ());
}

#[cfg(target_os = "android")]
pub fn app() -> Option<AppHandle> {
    android::APP.get().cloned()
}

#[cfg(not(windows))]
pub fn listening() -> bool {
    #[cfg(target_os = "android")]
    return sentinel::running();
    #[cfg(not(target_os = "android"))]
    false
}

#[cfg(mobile)]
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("telinha-live")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                app.manage(android::Live(api.register_android_plugin("app.telinha.desktop", "LivePlugin")?));
                let _ = android::APP.set(app.clone());
            }
            let _ = (&app, &api);
            Ok(())
        })
        .build()
}

#[cfg(target_os = "android")]
mod android {
    use super::sentinel;
    use jni::{JNIEnv, JavaVM, objects::{GlobalRef, JObject, JString, JValue}};
    use sealscreen_cloud::alerts::Alert;
    use serde::{Deserialize, Serialize, de::DeserializeOwned};
    use std::sync::{Arc, OnceLock};
    use tauri::{AppHandle, Manager};

    pub struct Live(pub tauri::plugin::PluginHandle<tauri::Wry>);

    pub static APP: OnceLock<AppHandle> = OnceLock::new();

    #[derive(Default, Deserialize)]
    pub struct Taken {
        #[serde(default)]
        pub room: Option<String>,
    }

    pub fn call<R: DeserializeOwned>(app: &AppHandle, command: &str, payload: impl Serialize) -> Result<R, String> {
        app.state::<Live>().0.run_mobile_plugin::<R>(command, payload).map_err(|error| error.to_string())
    }

    fn deliver(vm: &JavaVM, sink: &GlobalRef, alert: Alert) {
        let Ok(mut env) = vm.attach_current_thread() else { return };
        let sent = (|| -> jni::errors::Result<()> {
            let room = env.new_string(&alert.room)?;
            let title = env.new_string(&alert.title)?;
            let body = env.new_string(&alert.body)?;
            env.call_method(sink, "alert", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&room), JValue::Object(&title), JValue::Object(&body)])?;
            Ok(())
        })();
        if sent.is_err() {
            let _ = env.exception_clear();
        }
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_telinha_desktop_Sentinel_start<'local>(mut env: JNIEnv<'local>, _this: JObject<'local>, data_dir: JString<'local>, sink: JObject<'local>) {
        let Ok(dir) = env.get_string(&data_dir).map(String::from) else { return };
        sealscreen_cloud::set_data_dir(dir.into());
        let (Ok(vm), Ok(sink)) = (env.get_java_vm(), env.new_global_ref(sink)) else { return };
        sentinel::start(Arc::new(move |alert| deliver(&vm, &sink, alert)));
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_telinha_desktop_Sentinel_stop<'local>(_env: JNIEnv<'local>, _this: JObject<'local>) {
        sentinel::stop();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_telinha_desktop_Sentinel_poke<'local>(_env: JNIEnv<'local>, _this: JObject<'local>) {
        sentinel::poke();
        sealscreen_cloud::poke_passive();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_telinha_desktop_Sentinel_gone<'local>(_env: JNIEnv<'local>, _this: JObject<'local>) {
        let Some(app) = APP.get() else { return };
        crate::stream::streams_stop_all(app.state(), app.state());
        app.state::<crate::commands::State>().release_rooms();
    }
}

#[cfg(target_os = "android")]
mod sentinel {
    use anyhow::Context;
    use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
    use sealscreen_cloud::alerts::{self, Alert, Place, Preferences};
    use sealscreen_cloud::{Api, Group, LiveRoomHandle, RoomEvent, server};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    pub type Notify = Arc<dyn Fn(Alert) + Send + Sync>;

    enum Wake {
        Event(String, Box<RoomEvent>),
        Refresh,
        Retry,
        Stop,
    }

    static RUNNING: Mutex<Option<Sender<Wake>>> = Mutex::new(None);

    pub fn running() -> bool {
        RUNNING.lock().unwrap().is_some()
    }

    pub fn start(notify: Notify) {
        let mut running = RUNNING.lock().unwrap();
        if running.is_some() {
            return;
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        *running = Some(tx.clone());
        std::thread::Builder::new().name("telinha-sentinel".into()).spawn(move || run(rx, tx, notify)).ok();
    }

    pub fn stop() {
        if let Some(tx) = RUNNING.lock().unwrap().take() {
            let _ = tx.send(Wake::Stop);
        }
    }

    pub fn poke() {
        if let Some(tx) = RUNNING.lock().unwrap().as_ref() {
            let _ = tx.send(Wake::Retry);
        }
    }

    struct Known {
        api: Api,
        me: String,
        name: String,
        places: HashMap<String, (String, bool)>,
        people: HashMap<String, String>,
        groups: HashMap<String, Group>,
        live: HashMap<(String, String), i64>,
    }

    fn now() -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_millis() as i64).unwrap_or(0)
    }

    fn preferences() -> Preferences {
        let settings = std::fs::read(sealscreen_cloud::data_dir().join("settings.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or(serde_json::Value::Null);
        Preferences::read(&settings, now())
    }

    fn load(tx: &Sender<Wake>, rooms: &mut HashMap<String, LiveRoomHandle>) -> anyhow::Result<Known> {
        let api = Api::load();
        anyhow::ensure!(api.has_session(), "sem sessão");
        let features = server::features(api.server())?.context("a comunidade não respondeu")?;
        anyhow::ensure!(features.passive, "a comunidade não aceita conexões passivas");
        let me = api.me()?;
        let mut places = HashMap::new();
        let mut people = HashMap::new();
        for group in api.groups()?.groups {
            places.insert(group.id, (group.name, false));
        }
        for friend in api.friends()?.friends {
            people.insert(friend.user.id.clone(), friend.user.display_name.clone());
            if let Some(dm) = friend.dm_id {
                places.insert(dm, (friend.user.display_name, true));
            }
        }
        rooms.retain(|id, _| places.contains_key(id));
        for id in places.keys() {
            if rooms.contains_key(id) {
                continue;
            }
            let (tx, room) = (tx.clone(), id.clone());
            let live = api.spawn_passive_room(id, move |event| match event {
                Ok(event) => tx.send(Wake::Event(room.clone(), Box::new(event))).is_ok(),
                Err(_) => true,
            })?;
            rooms.insert(id.clone(), live);
        }
        Ok(Known { api, me: me.id, name: me.display_name, places, people, groups: HashMap::new(), live: HashMap::new() })
    }

    fn message(known: &mut Known, room: &str, event: &RoomEvent) -> Option<Alert> {
        let message = event.message.as_ref()?;
        let (name, private) = known.places.get(room)?.clone();
        let preferences = preferences();
        let channel = event.channel_id.as_deref();
        let bare = Place { group: room, name: &name, private, channel: channel.map(|id| (id, None)) };
        alerts::message_alert(&known.me, &bare, message, &|_| None, &preferences)?;
        let listed = known.groups.get(room).is_some_and(|group| channel.is_none_or(|id| group.channels.iter().any(|c| c.id == id)));
        if !private && !listed {
            if let Ok(group) = known.api.group(room) {
                known.groups.insert(room.to_string(), group);
            }
        }
        let group = known.groups.get(room);
        let titled = channel.map(|id| (id, group.and_then(|group| group.channels.iter().find(|c| c.id == id)).map(|c| c.name.as_str())));
        let place = Place { group: room, name: &name, private, channel: titled };
        let names = |id: &str| {
            if id == known.me {
                return Some(known.name.clone());
            }
            group.and_then(|group| group.members.iter().find(|member| member.id == id)).map(|member| member.display_name.clone()).or_else(|| known.people.get(id).cloned())
        };
        alerts::message_alert(&known.me, &place, message, &names, &preferences)
    }

    fn stream(known: &mut Known, room: &str, event: &RoomEvent) -> Option<Alert> {
        let stream = event.stream.as_ref()?;
        let (name, private) = known.places.get(room)?.clone();
        let place = Place { group: room, name: &name, private, channel: None };
        let alert = alerts::stream_alert(&known.me, &place, stream, &preferences())?;
        let at = now();
        let last = known.live.insert((room.to_string(), stream.user_id.clone()), at);
        if last.is_some_and(|last| at - last < 10 * 60_000) {
            return None;
        }
        Some(alert)
    }

    fn run(rx: Receiver<Wake>, tx: Sender<Wake>, notify: Notify) {
        let mut rooms = HashMap::new();
        let mut known: Option<Known> = None;
        let mut retry = Duration::from_secs(20);
        let mut refresh = Instant::now();
        loop {
            if known.is_none() {
                if let Ok(loaded) = load(&tx, &mut rooms) {
                    known = Some(loaded);
                    retry = Duration::from_secs(20);
                    refresh = Instant::now() + Duration::from_secs(6 * 3600);
                }
            }
            let wait = if known.is_some() { refresh.saturating_duration_since(Instant::now()) } else { retry };
            match rx.recv_timeout(wait) {
                Ok(Wake::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Wake::Refresh) => known = None,
                Ok(Wake::Retry) => {}
                Err(RecvTimeoutError::Timeout) => {
                    if known.is_none() {
                        retry = (retry * 2).min(Duration::from_secs(900));
                    }
                    known = None;
                }
                Ok(Wake::Event(room, event)) => {
                    let Some(known) = known.as_mut() else { continue };
                    let alert = match event.kind.as_str() {
                        "message.created" => message(known, &room, &event),
                        "stream.started" => stream(known, &room, &event),
                        "stream.stopped" => {
                            if let Some(user) = &event.user_id {
                                known.live.remove(&(room.clone(), user.clone()));
                            }
                            None
                        }
                        "friends.updated" | "group.deleted" | "member.removed" | "member.joined" | "channels.updated" | "group.updated" => {
                            let _ = tx.send(Wake::Refresh);
                            None
                        }
                        _ => None,
                    };
                    if let Some(alert) = alert {
                        notify(alert);
                    }
                }
            }
        }
        drop(rooms);
    }
}
