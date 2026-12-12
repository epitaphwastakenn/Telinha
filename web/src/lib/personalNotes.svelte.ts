import { readStore, writeStore } from './chatMemory.svelte';
import { app } from './state.svelte';

const noteMax = 256;
const saveDelay = 300;

class PersonalNotes {
  private notes: Record<string, string> = {};
  private version = $state(0);
  private owner: string | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;

  private load() {
    const me = app.account.me();
    if (!me || me === this.owner) return;
    this.save();
    this.owner = me;
    this.notes = readStore(`telinha.notes.${me}`, {});
  }

  of(user: string): string {
    this.load();
    void this.version;
    return this.notes[user] ?? '';
  }

  set(user: string, text: string) {
    this.load();
    const value = text.slice(0, noteMax);
    if (value.trim()) this.notes[user] = value;
    else delete this.notes[user];
    this.version++;
    if (this.timer) clearTimeout(this.timer);
    else addEventListener('pagehide', this.save, { once: true });
    this.timer = setTimeout(this.save, saveDelay);
  }

  private save = () => {
    if (!this.timer) return;
    clearTimeout(this.timer);
    this.timer = null;
    removeEventListener('pagehide', this.save);
    if (this.owner) writeStore(`telinha.notes.${this.owner}`, this.notes);
  };
}

export const personalNotes = new PersonalNotes();
