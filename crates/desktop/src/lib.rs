//! Telinha's backend. The desktop exe (`main.rs`) and the Android app both start it with
//! `run`.

mod api;
mod backdrop;
mod chat_media;
mod commands;
#[cfg(windows)]
mod dialog;
mod fonts;
#[cfg(windows)]
mod gif_cutout;
mod hotkeys;
mod images;
mod background;
mod media;
#[cfg(windows)]
mod notify;
#[cfg(not(windows))]
#[path = "notify_mobile.rs"]
mod notify;
mod profile;
mod provision;
mod screen_ping;
mod shell;
mod stream;
mod updater;
mod window;

use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    updater::startup();
    #[cfg(windows)]
    if !shell::claim_instance(updater::updated_from().is_some()) {
        return;
    }
    #[cfg(windows)]
    if !webview_present() {
        return;
    }
    #[cfg(desktop)]
    sealscreen_cloud::adopt_built_in();
    #[cfg(desktop)]
    if let Ok(runtime) = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build() {
        tauri::async_runtime::set(Box::leak(Box::new(runtime)).handle().clone());
    }
    // A panic's message and place go to a file.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::create_dir_all(sealscreen_cloud::data_dir());
        let _ = std::fs::write(commands::crash_path(), format!("{info}

{}", std::backtrace::Backtrace::force_capture()));
        default_hook(info);
    }));
    let builder = tauri::Builder::default();
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_opener::init()).plugin(tauri_plugin_notification::init()).plugin(updater::plugin()).plugin(background::plugin());
    builder
        .manage(commands::State::default())
        .manage(shell::Shell::default())
        .manage(hotkeys::Hotkeys::default())
        .manage(Arc::new(media::Store::default()))
        .manage(Arc::new(stream::Streams::default()))
        .manage(profile::ProfileDrafts::default())
        .manage(chat_media::Uploads::default())
        .register_asynchronous_uri_scheme_protocol("telinha", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let path = request.uri().path().to_string();
            let range = request.headers().get("range").and_then(|range| range.to_str().ok()).map(str::to_string);
            tauri::async_runtime::spawn_blocking(move || {
                let store = app.state::<Arc<media::Store>>().inner().clone();
                let api = app.state::<commands::State>().api();
                responder.respond(media::serve(&store, api, &path, range.as_deref()));
            });
        })
        .on_window_event(window::on_event)
        .setup(|app| {
            // Android keeps the app's files (settings, backdrops, the session) in its own
            // data directory; on Windows they stay in %LOCALAPPDATA%\SealScreen.
            #[cfg(not(windows))]
            sealscreen_cloud::set_data_dir(app.path().app_data_dir()?);
            #[cfg(windows)]
            std::thread::spawn(images::trim_old_cache);
            tauri::async_runtime::spawn_blocking(media::trim_disk_cache);
            window::open_main(app.handle())?;
            #[cfg(windows)]
            {
                shell::start_tray(app.handle());
                shell::listen_for_second_start(app.handle());
            }
            app.manage(notify::Alerts::start(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            background::background_set,
            background::background_status,
            background::background_allow,
            background::background_opened,
            commands::server_connect,
            commands::server_select,
            provision::community_inspect,
            provision::community_deploy,
            provision::community_admin,
            provision::community_update,
            shell::shell_prefs,
            shell::show_window,
            hotkeys::hotkeys_set,
            shell::tray_state,
            shell::autostart_get,
            shell::autostart_set,
            commands::settings_load,
            commands::settings_save,
            commands::session_load,
            commands::account_load,
            commands::api_usage,
            commands::backdrop_photo,
            commands::backdrop_fade,
            commands::backdrop_vignette,
            backdrop::backdrop_choose,
            backdrop::backdrop_import_bytes,
            backdrop::backdrop_fetch_gif,
            backdrop::backdrop_forget,
            commands::open_url,
            commands::log,
            commands::debug_dump,
            updater::update_check,
            updater::update_install,
            updater::updated_from,
            fonts::font_metrics,
            notify::notify_show,
            notify::notify_clear,
            notify::notify_flash,
            notify::taskbar_badge,
            api::api_update_group_icon,
            stream::share_sources,
            stream::share_start,
            stream::share_stop,
            stream::share_reconfigure_video,
            stream::share_reconfigure_audio,
            stream::share_set_muted,
            stream::share_quality,
            window::window_fullscreen,
            stream::watch_stop,
            stream::watch_ready,
            stream::watch_keyframe,
            stream::watch_visibility,
            stream::pip_frames,
            stream::pip_release,
            stream::streams_stop_all,
            stream::share_sources_cancel,
            stream::watch_self,
            stream::rtc_session,
            stream::rtc_subscribe,
            stream::rtc_subscribe_audio,
            stream::rtc_subscribe_camera,
            stream::rtc_camera_start,
            stream::rtc_camera_stop,
            stream::rtc_renegotiate,
            stream::rtc_close_subscriber,
            api::api_login,
            api::api_register,
            api::api_recover,
            api::api_renew_recovery_code,
            api::api_logout,
            api::api_group,
            api::api_friends,
            api::api_add_friend,
            api::api_accept_friend,
            api::api_remove_friend,
            api::api_messages,
            api::api_send_message,
            api::api_edit_message,
            api::api_delete_message,
            api::api_react,
            api::api_typing,
            api::api_create_channel,
            api::api_update_channel,
            api::api_delete_channel,
            api::api_create_role,
            api::api_update_role,
            api::api_delete_role,
            api::api_set_member_roles,
            api::api_gifs,
            api::api_create_group,
            api::api_invite_code,
            api::api_update_member,
            api::api_accept_invite,
            api::api_appearance,
            api::api_save_appearance,
            api::api_rename_group,
            api::api_remove_member,
            api::api_delete_group,
            api::room_watch,
            api::room_unwatch,
            api::room_signal,
            api::room_fast_poll,
            api::screen_ping_trigger,
            api::screen_laser_update,
            api::screen_draw_update,
            api::screen_draw_clear,
            api::screen_reaction_trigger,
            api::screen_gif_show,
            api::gif_bytes,
            api::screen_ping_clear,
            profile::profile_pick_image,
            profile::profile_pick_image_bytes,
            profile::profile_fetch_gif,
            profile::profile_preview,
            profile::profile_discard,
            profile::profile_save,
            chat_media::embed_fetch,
            chat_media::image_pick,
            chat_media::image_prepare_file,
            chat_media::image_prepare_bytes,
            chat_media::image_discard,
            chat_media::api_send_image_message,
            chat_media::save_image,
        ])
        .run(tauri::generate_context!())
        .expect("Telinha failed to start");
}

/// The page runs in Microsoft's WebView2, which Windows 11 has and Windows 10 gets with
/// Edge's updates. Without it no window could open: this says so and opens its download
/// page instead of failing silently (an update from the GPUI build may land here).
#[cfg(windows)]
fn webview_present() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
    use windows::core::w;
    if tauri::webview_version().is_ok() {
        return true;
    }
    unsafe {
        MessageBoxW(
            None,
            w!("O Telinha precisa do Microsoft Edge WebView2, que não está instalado neste computador.

A página para baixá-lo vai abrir agora. Instale o \"Evergreen Bootstrapper\" e abra o Telinha de novo."),
            w!("Telinha"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", "https://developer.microsoft.com/microsoft-edge/webview2/#download-section"])
        .spawn();
    false
}
