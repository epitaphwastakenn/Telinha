<!-- The picture-in-picture window's page: what `main.ts` mounts when the address has `?pip=<user>`
     (see `stage.togglePip`, which opens a second window on it). It has no state of its own:
     the main window sends it `pip-state` (settings for the look, the name, mute, whether the
     stream is still watched); its video comes over a WebRTC connection of its own (`rtcViewer`,
     video only), or for your own preview from Rust on a channel of its own (`pip_frames`);
     its buttons are sent back as `pip-action`. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { emitTo, listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { invoke } from '../../api';
  import { app } from '../../state.svelte';
  import type { Frame, PipState, StageGif, StageLaser, StagePing, StageReaction, StageStroke } from '../../stage.svelte';
  import type { Settings } from '../../theme';
  import { h264Decoder, jpegFrames, videoChannel, type Decoder } from '../../videoDecode';
  import { createRtcViewer, type RtcViewer } from '../../rtcViewer';
  import Tooltip from '../Tooltip.svelte';
  import PipView from './PipView.svelte';

  const params = new URLSearchParams(location.search);
  const user = params.get('pip') ?? '';
  const room = params.get('room') ?? '';
  const isSelf = params.get('self') === '1';
  let name = $state('');
  let muted = $state(false);
  let pings = $state<StagePing[]>([]);
  let lasers = $state<StageLaser[]>([]);
  let drawings = $state<StageStroke[]>([]);
  let reactions = $state<StageReaction[]>([]);
  let gifs = $state<StageGif[]>([]);
  let frame = $state.raw<Frame | null>(null);
  let viewer: RtcViewer | null = null;
  const ready = () => {
    if (room) void invoke('watch_ready', { room, user }).catch(() => {});
  };

  const action = (kind: 'mute' | 'back' | 'close') => void emitTo('main', 'pip-action', { kind });

  onMount(() => {
    const resize = () => {
      app.layout.viewportW = innerWidth;
      app.layout.viewportH = innerHeight;
    };
    resize();
    addEventListener('resize', resize);

    let decoder: Decoder | null = null;
    let gone = false;
    const sink = {
      frame: (bitmap: ImageBitmap) => {
        if (gone) return bitmap.close();
        const old = frame;
        frame = bitmap;
        if (old instanceof ImageBitmap) old.close();
      },
      first: () => {},
    };
    if (isSelf) {
      const channel = videoChannel({
        push: (data) => decoder?.push(data),
        reset: () => decoder?.reset(),
        close: () => decoder?.close(),
      });
      void invoke<'h264' | 'jpeg'>('pip_frames', { user, onFrame: channel })
        .then((kind) => {
          decoder = kind === 'jpeg' ? jpegFrames(sink) : h264Decoder(user, sink);
        })
        .catch((e) => {
          console.error('pip_frames', e);
          void getCurrentWindow().close();
        });
    } else {
      viewer = createRtcViewer({
        room,
        user,
        volume: 0,
        skipAudio: true,
        owner: 'pip',
        onStream: (s) => {
          if (!gone) frame = s;
        },
        onFirstFrame: ready,
        onEnded: () => void getCurrentWindow().close(),
      });
    }
    const unload = () => viewer?.stop(true);
    addEventListener('beforeunload', unload);

    const unlisten = listen<PipState>('pip-state', ({ payload }) => {
      app.settings = payload.settings as Settings;
      app.applySettings();
      name = payload.name;
      muted = payload.muted;
      pings = payload.pings ?? [];
      lasers = payload.lasers ?? [];
      drawings = payload.drawings ?? [];
      reactions = payload.reactions ?? [];
      gifs = payload.gifs ?? [];
      // The stream ended or you stopped watching it.
      if (!payload.watching) void getCurrentWindow().close();
    });
    // Asks the main window what to show, now that it is listening.
    void unlisten.then(() => emitTo('main', 'pip-ready', { label: getCurrentWindow().label }));
    return () => {
      gone = true;
      removeEventListener('resize', resize);
      removeEventListener('beforeunload', unload);
      void unlisten.then((fn) => fn());
      unload();
      viewer = null;
      decoder?.close();
      if (frame instanceof ImageBitmap) frame.close();
    };
  });
</script>

<PipView
  {user}
  {frame}
  {name}
  {muted}
  {pings}
  {lasers}
  {drawings}
  {reactions}
  {gifs}
  onmute={() => action('mute')}
  onback={() => action('back')}
  onclose={() => void getCurrentWindow().close()}
  onFirstFrame={() => viewer?.notifyFirstFrame()}
/>
<Tooltip />
