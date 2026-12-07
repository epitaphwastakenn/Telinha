import { readStore, writeStore } from './chatMemory.svelte';
import { app } from './state.svelte';

const noteMax = 256;

class PersonalNotes {
  private notes = $state<Record<string, string>>({});
  private owner: string | null = null;

  private load() {
    const me = app.me();
    if (!me || me === this.owner) return;
    this.owner = me;
    this.notes = readStore(`telinha.notes.${me}`, {});
  }

  of(user: string): string {
    this.load();
    return this.notes[user] ?? '';
  }

  set(user: string, text: string) {
    this.load();
    const value = text.slice(0, noteMax);
    if (value.trim()) this.notes[user] = value;
    else delete this.notes[user];
    if (this.owner) writeStore(`telinha.notes.${this.owner}`, $state.snapshot(this.notes));
  }
}

export const personalNotes = new PersonalNotes();
