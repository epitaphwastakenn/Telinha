import { animating, approach } from '../anim.svelte';
import { app, isDm } from '../state.svelte';
import type { Stage } from './stage.svelte';

export class DmStore {
  private hiddenWas = false;

  constructor(private stage: Stage) {}

  step(dt: number, m: number | null) {
    this.follow();
    // A stage that appears (a stream starting) is already where the viewer left it.
    const cover = app.chat.dmHidden ? 1 : 0;
    if (this.live()) app.chat.dmHiddenAnim = approach(app.chat.dmHiddenAnim, cover, 14, dt, m);
    else app.chat.dmHiddenAnim = cover;
  }

  /** The open private conversation has its stage up: someone there is live. */
  live(): boolean {
    const group = app.rooms.selected;
    return (
      !!group &&
      isDm(group) &&
      (app.rooms.selectedStreams.length > 0 || (this.stage.share.running && app.rooms.sharingGroup === group.id))
    );
  }

  /** The stage of the open private conversation covers its chat. */
  chatHidden(): boolean {
    return app.chat.dmHidden && this.live();
  }

  /** Lets the stage of a private conversation cover its chat, or gives the chat back.
   *  The choice sticks for the next streams, until it is switched back. */
  toggleChat() {
    app.chat.dmHidden = !app.chat.dmHidden;
    app.chat.picker = null;
    app.chat.stick = true;
    this.follow();
    animating();
  }

  /** The chat of a private conversation went under the stage or came back (also when a
   *  stream starts or ends): its unread count follows. */
  private follow() {
    const hidden = this.chatHidden();
    if (hidden === this.hiddenWas) return;
    this.hiddenWas = hidden;
    if (!hidden) app.chat.syncRoom();
  }
}
