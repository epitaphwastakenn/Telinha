import { animating } from '../anim.svelte';
import { invoke } from '../api';
import { app } from '../state.svelte';
import type { RoomEvent } from '../types';
import { annotationScaleOf } from './annotationMath';
import { stageReactionMs } from './constants';
import { rasterizeEmojiPng, sentEmojiSprites } from './emojiSprite';
import { resolveStageUser } from './lookup';
import type { Stage } from './stage.svelte';
import type { ReactionCombo, StageReaction } from './types';

export class ReactionStore {
  /** Active floating live emoji reactions per target stream user_id. */
  items = $state<Record<string, StageReaction[]>>({});
  /** Active hype combo counters per target stream user_id. */
  combos = $state<Record<string, ReactionCombo>>({});
  /** Stream user_id whose quick reaction bar is currently open. */
  barStream = $state<string | null>(null);
  private nextId = 1;
  private lastSent = 0;
  private cleanupTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(private stage: Stage) {}

  toggleBar(userId: string) {
    if (this.barStream === userId) {
      this.barStream = null;
      return;
    }
    this.stage.filters.menuStream = null;
    this.stage.controls.moreMenu = null;
    this.barStream = userId;
    this.stage.controls.poke();
    animating();
  }

  send(target: string, emoji: string) {
    const me = app.account.me();
    const groupId = app.rooms.watchRooms[target] ?? app.rooms.selected?.id;
    if (!me || !groupId || !emoji) return;
    const now = performance.now();
    if (now - this.lastSent < 95) return;
    this.lastSent = now;

    // Keep recent emojis fresh
    if (!app.settings.recent_emojis.includes(emoji)) {
      app.settings.recent_emojis = [emoji, ...app.settings.recent_emojis.filter((e) => e !== emoji)].slice(0, 18);
      app.saveSettings();
    }

    this.spawn(target, me, emoji, groupId);
    void invoke('room_signal', { room: groupId, payload: JSON.stringify({ type: 'stage.react', target, emoji }) }).catch(() => {});
  }

  private triggerScreen(emoji: string) {
    const scale = annotationScaleOf(app.settings.annotation_size);
    const monitor = this.stage.share.sharingMonitor;
    if (sentEmojiSprites.has(emoji)) {
      void invoke('screen_reaction_trigger', { monitor, emoji, spritePng: null, scale }).catch(() => {});
      return;
    }
    void rasterizeEmojiPng(emoji).then((bytes) => {
      if (bytes) sentEmojiSprites.add(emoji);
      void invoke('screen_reaction_trigger', { monitor: this.stage.share.sharingMonitor, emoji, spritePng: bytes, scale }).catch(() => {});
    });
  }

  private spawn(target: string, userId: string, emoji: string, roomId: string) {
    const now = Date.now();
    const id = this.nextId++;
    const info = resolveStageUser(roomId, userId);

    if (app.settings.show_stage_annotations && app.settings.show_floating_reactions) {
      const u1 = ((id * 0.618034) % 1 + 1) % 1;
      const u2 = ((id * 0.381966) % 1 + 1) % 1;
      const item: StageReaction = {
        id,
        user_id: userId,
        display_name: info.display_name,
        emoji,
        lane: 6 + u1 * 20,
        sway: (u2 - 0.5) * 38,
        rot: (u1 - 0.5) * 28,
        scale: 0.92 + u2 * 0.32,
        at: now,
      };
      const prev = (this.items[target] ?? []).filter((r) => now - r.at < stageReactionMs);
      if (prev.length >= 22) prev.shift();
      this.items[target] = [...prev, item];

      // Update Hype Combo counter when reactions arrive within 2.3s
      const curCombo = this.combos[target];
      if (curCombo && now - curCombo.at < 2300) {
        this.combos[target] = { emoji, count: curCombo.count + 1, bump: curCombo.bump + 1, at: now };
      } else {
        this.combos[target] = { emoji, count: 1, bump: 1, at: now };
      }
      this.schedulePrune();
    }

    const me = app.account.me();
    if (app.rooms.sharing && target === me && app.rooms.sharingGroup === roomId && app.settings.show_screen_annotations) {
      this.triggerScreen(emoji);
    }
  }

  private schedulePrune() {
    if (this.cleanupTimer) return;
    this.cleanupTimer = setTimeout(() => {
      this.cleanupTimer = null;
      const now = Date.now();
      let anyLeft = false;
      for (const [k, list] of Object.entries(this.items)) {
        const alive = list.filter((r) => now - r.at < stageReactionMs);
        if (alive.length === 0) delete this.items[k];
        else {
          this.items[k] = alive;
          anyLeft = true;
        }
      }
      for (const [k, c] of Object.entries(this.combos)) {
        if (now - c.at >= 2350) delete this.combos[k];
        else anyLeft = true;
      }
      if (anyLeft) this.schedulePrune();
    }, 650);
  }

  onReact(roomId: string, event: RoomEvent, me: string | null) {
    const sender = event.user_id;
    const target = event.target;
    const emoji = event.emoji;
    if (!sender || !target || !emoji || sender === me) return;
    this.spawn(target, sender, emoji, roomId);
  }

  streamStopped(uid: string) {
    delete this.items[uid];
    delete this.combos[uid];
  }
}
