// The Rust side: commands, and pictures it serves under `telinha://`.
import { invoke } from '@tauri-apps/api/core';

export { invoke };

/** Address of something served under `telinha://` (WebView2 reaches it over http). */
export function media(path: string): string {
  return `http://telinha.localhost/${path}`;
}

export const avatarUrl = (user: string, version: number) => (version > 0 ? media(`avatar/${user}/${version}`) : '/avatar.png');
export const bannerUrl = (user: string, version: number) => media(`banner/${user}/${version}`);
export const iconUrl = (group: string, version: number) => media(`icon/${group}/${version}`);
