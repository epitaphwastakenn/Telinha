// The big dialogs (Settings, the profile editor, group settings) on a phone: there is no
// room for the column beside the page, so the column is a page of its own. Picking one
// of its items shows that page; the page's back button shows the column again. The
// dialogs mark their parts for app.css: `shell-frame` (with `mobile` and `page`),
// `shell-nav`, `shell-page`, `shell-columns`, and `data-nav-item` on each item.

import { app } from './state.svelte';

export const mobileShell = $state({ page: false });

/** A dialog opened: it starts on its column. */
export function shellOpened() {
  mobileShell.page = false;
}

// After the item's own click (bubbling to the window comes last).
addEventListener('click', (e) => {
  if (!app.layout.mobile) return;
  const item = (e.target as Element | null)?.closest?.('[data-nav-item]');
  if (item?.closest('.shell-nav')) mobileShell.page = true;
});
