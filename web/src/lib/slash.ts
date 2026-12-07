export interface SlashCommand {
  name: string;
  hint: string;
  takesText: boolean;
}

export type SlashResult = { kind: 'send'; text: string } | { kind: 'gif'; query: string } | { kind: 'dnd' } | { kind: 'mute' };

export const slashCommands: SlashCommand[] = [
  { name: 'gif', hint: 'Procura um GIF', takesText: true },
  { name: 'spoiler', hint: 'Esconde o texto até alguém clicar', takesText: true },
  { name: 'shrug', hint: 'Adiciona ¯\\_(ツ)_/¯', takesText: true },
  { name: 'flip', hint: 'Adiciona (╯°□°)╯︵ ┻━┻', takesText: true },
  { name: 'unflip', hint: 'Adiciona ┬─┬ノ( º _ ºノ)', takesText: true },
  { name: 'nperturbe', hint: 'Liga o Não perturbe por 1 hora', takesText: false },
  { name: 'silenciar', hint: 'Silencia esta conversa', takesText: false }
];

export function typedSlash(before: string): string | null {
  if (!before.startsWith('/')) return null;
  const partial = before.slice(1);
  return /\s/.test(partial) ? null : partial.toLowerCase();
}

export function matchingSlash(partial: string): SlashCommand[] {
  return slashCommands.filter((command) => command.name.startsWith(partial) && command.name !== partial);
}

export function runSlash(draft: string): SlashResult | null {
  const match = /^\/([a-z]+)(?:\s+([\s\S]*))?$/i.exec(draft.trim());
  if (!match) return null;
  const rest = match[2]?.trim() ?? '';
  const joined = (face: string) => ({ kind: 'send' as const, text: rest ? `${rest} ${face}` : face });
  switch (match[1].toLowerCase()) {
    case 'gif':
      return { kind: 'gif', query: rest };
    case 'spoiler':
      return rest ? { kind: 'send', text: `||${rest}||` } : null;
    case 'shrug':
      return joined('¯\\\\\\_(ツ)\\_/¯');
    case 'flip':
      return joined('(╯°□°)╯︵ ┻━┻');
    case 'unflip':
      return joined('┬─┬ノ( º \\_ ºノ)');
    case 'nperturbe':
      return { kind: 'dnd' };
    case 'silenciar':
      return { kind: 'mute' };
    default:
      return null;
  }
}
