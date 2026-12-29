import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { untrack } from 'svelte';
import { onFrame } from '../anim.svelte';
import { invoke } from '../api';
import { hooks } from '../friends.svelte';
import { globalActions, keysOf } from '../shortcuts';
import { app, hooks as appHooks } from '../state.svelte';
import type { StreamInfo } from '../types';
import { stage } from './stage.svelte';

// ---- wiring --------------------------------------------------------------------------

/** Starts what the stage needs besides its views: its frames, the events of the engine,
 *  the keys it hands out, and the rules `SealScreenApp` applies as the room changes.
 *  Call it once after `app.boot.start()` (e.g. from `App.svelte`'s `onMount`); returns what stops it. */
export function installStage(): () => void {
  appHooks.dmLive = () => stage.dm.live();
  appHooks.stageRoomEvent = (room, event) => stage.handleRoomEvent(room, event);
  const stops: (() => void)[] = [];
  const unlisten: Promise<UnlistenFn>[] = [];

  stops.push(onFrame((dt) => stage.step(dt)));

  const visibility = () => stage.watch.setWindowHidden(document.hidden, document.hidden);
  document.addEventListener('visibilitychange', visibility);
  stops.push(() => document.removeEventListener('visibilitychange', visibility));
  unlisten.push(listen<boolean>('window-minimized', ({ payload }) => payload || stage.watch.setWindowHidden(false)));

  if (!app.layout.mobile) {
    try {
      const win = getCurrentWindow();
      const hiddenCheck = () => {
        if (stage.pip.waiting()) void Promise.all([win.isMinimized(), win.isVisible()]).then(([min, visible]) => (min || !visible) && stage.pip.windowHidden()).catch(() => {});
      };
      unlisten.push(
        win.onFocusChanged(({ payload }) => {
          if (payload) {
            stage.watch.setWindowHidden(false);
            stage.pip.windowFocused();
          } else setTimeout(hiddenCheck, 300);
        }),
        win.onResized(hiddenCheck),
        listen('hidden-to-tray', () => stage.pip.windowHidden()),
      );
    } catch {}
  }

  hooks.watchStream = (id) => stage.watch.start(id);
  appHooks.streamChanged = (room, before, stream) => stage.watch.streamChanged(room, before, stream);
  appHooks.stageRoomGone = (room) => stage.camera.groupForgotten(room);
  hooks.toggleShare = () => stage.share.toggle();

  // The engine's news: our stream (`Message::Stream`, `StreamStopped`) and the streams we watch.
  unlisten.push(
    listen<{ kind: 'reconnecting' } | { kind: 'started'; stream: StreamInfo } | { kind: 'failed'; error: string } | { kind: 'stopped'; error?: string | null }>(
      'share',
      ({ payload }) => {
        if (payload.kind === 'reconnecting') stage.share.dropped();
        else if (payload.kind === 'started') stage.share.started(payload.stream);
        else if (payload.kind === 'failed') stage.share.failed(payload.error);
        else stage.share.stopped(payload.error ?? null);
      },
    ),
    listen<{ user: string; error?: string | null }>('watch', ({ payload }) => stage.watch.ended(payload.user, payload.error ?? null)),
    listen('tray-clear-drawings', () => stage.draw.clearOnSharedScreen()),
    listen<string>('hotkey', ({ payload }) => stage.screen.runHotkey(payload)),
    // The picture-in-picture window's buttons, and its asking for what to show.
    listen<{ kind: 'mute' | 'back' | 'close' }>('pip-action', ({ payload }) => {
      const user = stage.pip.user();
      if (!user) return;
      if (payload.kind === 'mute') stage.volume.toggleMute(user);
      else if (payload.kind === 'back') {
        void invoke('show_window').catch(() => {});
        stage.pip.bringBack(user);
      } else void stage.pip.toggle(user);
    }),
    listen<{ label: string }>('pip-ready', ({ payload }) => {
      void [stage.pings.items, stage.laser.lasers, stage.draw.strokes];
      const state = stage.pip.state();
      if (state && stage.pip.current?.window.label === payload.label) void emitTo(payload.label, 'pip-state', state).catch(() => {});
    }),
  );

  const root = $effect.root(() => {
    // A room is left: what was pinned or open in the stage goes (`select_group`, `go_home`).
    let room: string | null | undefined;
    $effect(() => {
      const id = app.rooms.selected?.id ?? null;
      untrack(() => {
        if (room !== undefined && id !== room) {
          stage.tiles.focused = null;
          stage.controls.cinemaMode = false;
          stage.controls.moreMenu = null;
          stage.filters.menuStream = null;
          stage.reactions.barStream = null;
          stage.volume.closeMenu();
        }
        room = id;
      });
    });

    // A watched stream ends when it is gone from the room it was in, whatever room is open.
    $effect(() => {
      const ended: string[] = [];
      for (const user of app.rooms.watching) {
        const streams = app.rooms.streams[app.rooms.watchRooms[user]];
        if (!streams?.some((s) => s.user_id === user)) ended.push(user);
      }
      if (ended.length) untrack(() => ended.forEach((user) => stage.watch.stop(user)));
    });

    // The settings open over the stage (`toggle_settings`), or you sign out (`Message::LoggedOut`).
    $effect(() => {
      if (app.dialogs.settingsOpen) untrack(() => stage.volume.closeMenu());
    });
    $effect(() => {
      if (!app.account.user) untrack(() => stage.clearFrames());
    });

    // The lookup for the share dialog stops once the dialog is gone.
    $effect(() => {
      if (!app.dialogs.shareOpen && app.dialogs.shareModalAnim === 0) untrack(() => stage.share.cancelSources());
    });

    // Where each stream is shown (`update_watch_visibility`, run on every render there).
    $effect(() => {
      void [app.rooms.watching, app.rooms.watchRooms, app.rooms.selected?.id, app.rooms.stageView, app.rooms.selectedStreams, stage.tiles.focused, stage.pip.current];
      untrack(() => stage.watch.updateVisibility());
    });

    $effect(() => {
      const on = app.rooms.sharing && !app.layout.mobile && !stage.screen.hotkeysPaused;
      const bindings = on ? globalActions.map((id): [string, string] => [id, keysOf(app.settings, id)]).filter(([, keys]) => keys !== '') : [];
      untrack(() => stage.screen.setHotkeys(bindings));
    });

    $effect(() => {
      const level = Number(app.settings.share_quality ?? 0);
      untrack(() => void invoke('share_quality', { level }).catch(() => {}));
    });

    // What the picture-in-picture window shows follows the app.
    $effect(() => {
      const state = stage.pip.state();
      if (!state) return;
      untrack(() => {
        const label = stage.pip.current?.window.label;
        if (label) void emitTo(label, 'pip-state', state).catch(() => {});
        // The stream ended or you stopped watching it.
        if (!state.watching) void stage.pip.toggle(stage.pip.user()!);
      });
    });
  });
  stops.push(root);

  return () => {
    stops.forEach((stop) => stop());
    unlisten.forEach((u) => void u.then((fn) => fn()));
  };
}

/*
 * docs: the Rust side this module asks for (see the report for signatures)
 *
 *  invoke('share_sources', { onEvent: Channel<ShareSourceEvent> })    refresh_share_sources
 *  invoke('share_sources_cancel')                                      (drops the lookup)
 *  invoke('share_start', { group, monitor, width, height, fps, audioProcesses, channelId, userId, displayName })
 *  invoke('share_stop')                                                stream_stop.send(())
 *  invoke('rtc_session', { room }) -> sessionId                        (watched streams: see `rtcViewer.ts`)
 *  invoke('rtc_subscribe', { room, sessionId, publisherId, owner }) -> { sdp, subscription_id, mids }
 *  invoke('rtc_subscribe_audio', { room, sessionId, publisherId }) -> { sdp, subscription_id, mids } | null
 *  invoke('rtc_renegotiate', { room, sessionId, sdp })
 *  invoke('rtc_close_subscriber', { room, sessionId, mids, subscriptionId, publisherId, paused })
 *  invoke('watch_self', { user, monitor, fps, onFrame })
 *  invoke('watch_stop', { user })
 *  invoke('watch_ready', { room, user })                               (first frame of a connection)
 *  invoke('watch_visibility', { user, bits })
 *  invoke('pip_frames', { user, onFrame })                             (picture-in-picture window's own channel)
 *  invoke('pip_release', { user })                                     (the window is gone)
 *  invoke('streams_stop_all')                                          (logging out)
 *  events: 'share' { kind: 'started' | 'reconnecting' | 'failed' | 'stopped' }, 'watch' { user, error }, 'window-minimized' boolean
 */
