// Opens an address in the user's browser (GPUI's `cx.open_url`).
import { invoke } from './api';

export function openUrl(url: string) {
  void invoke('open_url', { url });
}
