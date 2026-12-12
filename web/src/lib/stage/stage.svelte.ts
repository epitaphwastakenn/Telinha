import { animating } from '../anim.svelte';
import { CameraStore } from './camera.svelte';
import { app } from '../state.svelte';
import { motionSpeed } from '../theme';
import type { RoomEvent } from '../types';
import { ControlsStore } from './controls.svelte';
import { DmStore } from './dm.svelte';
import { DrawStore } from './draw.svelte';
import { FilterStore } from './filters.svelte';
import { GifStore } from './gifs.svelte';
import { LaserStore } from './laser.svelte';
import { PingStore } from './pings.svelte';
import { PipStore } from './pip.svelte';
import { ReactionStore } from './reactions.svelte';
import { handleRoomEvent } from './roomEvents';
import { ScreenStore } from './screen.svelte';
import { ShareStore } from './share.svelte';
import { TileStore } from './tiles.svelte';
import { VideoStore } from './video.svelte';
import { VolumeStore } from './volume.svelte';
import { WatchStore } from './watch.svelte';
import { ZoomStore } from './zoom.svelte';

export class Stage {
  readonly video = new VideoStore(this);
  readonly controls = new ControlsStore(this);
  readonly filters = new FilterStore(this);
  readonly reactions = new ReactionStore(this);
  readonly gifs = new GifStore(this);
  readonly tiles = new TileStore(this);
  readonly volume = new VolumeStore(this);
  readonly watch = new WatchStore(this);
  readonly dm = new DmStore(this);
  readonly share = new ShareStore(this);
  readonly camera = new CameraStore(this);
  readonly pip = new PipStore(this);
  readonly zoom = new ZoomStore();
  readonly screen = new ScreenStore(this);
  readonly pings = new PingStore(this);
  readonly laser = new LaserStore(this);
  readonly draw = new DrawStore(this);

  /** The stage's share of `update_animations` (and `tick_chat`'s `dm_hidden_anim`). */
  step(dt: number) {
    const m = motionSpeed(app.settings);
    this.volume.step(dt, m);
    this.tiles.step(dt, m);
    this.dm.step(dt, m);

    const now = performance.now();
    let activeAnnotations = false;
    if (this.pings.step(now)) activeAnnotations = true;
    if (this.laser.step(now)) activeAnnotations = true;
    if (this.draw.step(now)) activeAnnotations = true;
    if (this.zoom.step(dt, m)) activeAnnotations = true;
    if (activeAnnotations) animating();
  }

  clearFrames() {
    this.video.clear();
    this.pings.clear();
    this.laser.clear();
    this.draw.clear();
    this.zoom.clear();
    const me = app.account.me();
    if (me) this.draw.dropSharerStrokes(me);
    this.screen.clearAnnotations();
  }

  handleRoomEvent(roomId: string, event: RoomEvent) {
    handleRoomEvent(this, roomId, event);
  }
}

export const stage = new Stage();
