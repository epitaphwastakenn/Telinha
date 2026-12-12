import type { Layout, LayoutLimits, RightPanel } from './types';

const contentForPanel = 440;
const contentForRail = 400;

/** How much of the content stays in sight beside a phone's side panel (Discord's peek). */
export const mobilePeek = 56;

/** The phone layout: each side panel is nearly the whole width, the content all of it. */
export function mobileLayout(viewport: number, limits: LayoutLimits): Layout {
  return {
    sidebar: Math.max(viewport - limits.serverRailW - mobilePeek, limits.sidebarMin),
    right: 'Full',
    rightW: Math.max(viewport - mobilePeek, limits.membersMin),
    content: viewport,
  };
}

export function computeLayout(viewport: number, sidebarWidth: number, membersWidth: number, membersOpen: boolean, membersAnim: number, limits: LayoutLimits): Layout {
  const sidebar = Math.min(Math.max(sidebarWidth, limits.sidebarMin), limits.sidebarMax, Math.max(viewport * 0.24, limits.sidebarMin));
  const free = viewport - limits.serverRailW - sidebar;
  const panel = Math.min(Math.max(membersWidth, limits.membersMin), limits.membersMax, Math.max(viewport * 0.26, limits.membersMin));
  const collapsed = !membersOpen && membersAnim <= 0.01;
  let right: RightPanel, rightW: number;
  if (!collapsed && free - panel >= contentForPanel) {
    right = 'Full';
    rightW = limits.railW + (panel - limits.railW) * membersAnim;
  } else if (free - limits.railW >= contentForRail) {
    right = 'Rail';
    rightW = limits.railW;
  } else {
    right = 'Hidden';
    rightW = 0;
  }
  return { sidebar, right, rightW, content: free - rightW };
}
