import { app } from '../state.svelte';
import type { RoomEvent } from '../types';
import type { Stage } from './stage.svelte';

/** Handles live room events for stage pings, lasers, and stream/member stops. */
export function handleRoomEvent(stage: Stage, roomId: string, event: RoomEvent) {
  const me = app.account.me();
  switch (event.type) {
    case 'room.snapshot':
      stage.watch.say(roomId);
      stage.camera.snapshot(roomId, event.streams);
      return;
    case 'stage.ping':
      stage.pings.onPing(roomId, event, me);
      break;
    case 'stage.laser':
      stage.laser.onLaser(roomId, event, me);
      break;
    case 'stage.draw.lock':
      stage.draw.onLock(event, me);
      break;
    case 'stage.draw':
      stage.draw.onDraw(roomId, event, me);
      break;
    case 'stage.draw.clear':
      stage.draw.onClear(roomId, event, me);
      break;
    case 'stage.react':
      stage.reactions.onReact(roomId, event, me);
      break;
    case 'stage.gif':
      stage.gifs.onGif(roomId, event, me);
      break;
    case 'stream.stopped': {
      const uid = event.user_id;
      if (!uid) return;
      stage.camera.streamGone(roomId, uid);
      delete stage.pings.items[uid];
      stage.draw.dropTarget(uid);
      stage.reactions.streamStopped(uid);
      stage.gifs.streamStopped(uid);
      delete stage.draw.locked[uid];
      delete stage.draw.allowed[uid];
      if (stage.controls.moreMenu?.stream === uid) stage.controls.moreMenu = null;
      stage.pip.forgetReturn(uid);
      if (stage.reactions.barStream === uid) stage.reactions.barStream = null;
      if (stage.filters.menuStream === uid) stage.filters.menuStream = null;
      stage.laser.streamStopped(uid);
      stage.draw.streamStopped(uid);
      break;
    }
    case 'member.offline':
      stage.laser.memberOffline(roomId, event);
      break;
  }
}
