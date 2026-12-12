export const wrapMarkers: Record<string, string> = { b: '**', i: '*', e: '`' };
/** Suggestions listed for an `@name` (`MENTION_SUGGESTIONS`). */
export const mentionSuggestions = 8;
/** Suggestions listed for a `:emoji` (`suggestions`). */
export const emojiSuggestions = 8;

export function toggleWrap(draft: string, start: number, end: number, marker: string): { draft: string; start: number; end: number } {
  const size = marker.length;
  const wrapped = draft.slice(Math.max(start - size, 0), start) === marker && draft.slice(end, end + size) === marker;
  const middle = draft.slice(start, end);
  const shift = wrapped ? -size : size;
  return {
    draft: wrapped
      ? draft.slice(0, start - size) + middle + draft.slice(end + size)
      : draft.slice(0, start) + marker + middle + marker + draft.slice(end),
    start: start + shift,
    end: end + shift,
  };
}

export function replaceBefore(draft: string, caret: number, remove: number, text: string): { draft: string; at: number } {
  const end = Math.min(caret, draft.length);
  const start = Math.max(end - remove, 0);
  return { draft: draft.slice(0, start) + text + draft.slice(end), at: start + text.length };
}

export function chosenIndex(suggest: number, total: number): number {
  return Math.min(suggest, Math.max(total - 1, 0));
}

export function stepChosen(chosen: number, total: number, step: 1 | -1): number {
  return (chosen + total + step) % total;
}
