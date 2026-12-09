export const serverHost = (url: string) => url.replace(/^https?:\/\//, '');

export function isAddress(text: string): boolean {
  const value = text.trim();
  if (!value || /\s/.test(value)) return false;
  return value.includes('://') || value.includes('.') || value.toLowerCase().startsWith('localhost');
}

export const inviteLink = (server: string, code: string) => `${server}/i/${code}`;

export function readInvite(text: string): { host: string | null; code: string } {
  const value = text.trim();
  const found = value.match(/^(?:https?:\/\/)?([^/\s]+)\/i\/([A-Za-z0-9_-]+)/i);
  return found ? { host: found[1].toLowerCase(), code: found[2] } : { host: null, code: value };
}

const pickKey = 'telinha.pickCommunity';

export function takePickRequest(): boolean {
  try {
    const asked = sessionStorage.getItem(pickKey) === '1';
    sessionStorage.removeItem(pickKey);
    return asked;
  } catch {
    return false;
  }
}

export function askToPick() {
  try {
    sessionStorage.setItem(pickKey, '1');
  } catch {
    return;
  }
}
