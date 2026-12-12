export const limitWarning = 900;
export const limitAmber = 0xf5b942;

export function reactionLine(names: string[], emoji: string): string {
  if (names.length === 0) return '';
  if (names.length === 1) return `${names[0]} reagiu com ${emoji}`;
  if (names.length - 1 < 4) return `${names.slice(0, -1).join(', ')} e ${names[names.length - 1]} reagiram com ${emoji}`;
  return `${names.length} pessoas reagiram com ${emoji}`;
}

export function typingLine(n: string[]): string | null {
  if (n.length === 0) return null;
  if (n.length === 1) return `${n[0]} está digitando…`;
  if (n.length === 2) return `${n[0]} e ${n[1]} estão digitando…`;
  if (n.length === 3) return `${n[0]}, ${n[1]} e ${n[2]} estão digitando…`;
  return 'Várias pessoas estão digitando…';
}

export function limitNote(stored: number, limit: number, short: boolean, danger: number, muted: number): { warning: string | null; color: number } {
  if (stored >= limit) {
    return { warning: short ? 'Limite: as antigas se apagam' : 'Limite atingido: cada mensagem nova apaga a mais antiga', color: danger };
  }
  if (stored >= Math.min(limitWarning, limit)) {
    return { warning: short ? 'Perto do limite' : 'Perto do limite: as mensagens mais antigas vão se apagar sozinhas', color: limitAmber };
  }
  return { warning: null, color: muted };
}

export function storedLabel(stored: number, limit: number): string {
  return `${Math.min(stored, limit)}/${limit}`;
}

export function jumpLabel(newBelow: number): string {
  return newBelow > 0 ? (newBelow === 1 ? '1 mensagem nova' : `${newBelow} mensagens novas`) : 'Você está vendo mensagens antigas';
}
