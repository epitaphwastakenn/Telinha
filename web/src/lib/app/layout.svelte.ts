import { MEMBERS_MAX, MEMBERS_MIN, RAIL_W, SERVER_RAIL_W, SIDEBAR_MAX, SIDEBAR_MIN } from '../theme';
import type { App } from './app.svelte';
import { computeLayout, mobileLayout } from './layoutMath';
import type { Layout, LayoutLimits } from './types';

const limits: LayoutLimits = { sidebarMin: SIDEBAR_MIN, sidebarMax: SIDEBAR_MAX, membersMin: MEMBERS_MIN, membersMax: MEMBERS_MAX, railW: RAIL_W, serverRailW: SERVER_RAIL_W };

export class LayoutStore {
  viewportW = $state(1180);
  viewportH = $state(720);
  sidebarWidth = $state(260);
  membersWidth = $state(280);
  membersOpen = $state(true);
  membersAnim = $state(1);
  resizingSidebar = $state(false);
  resizingMembers = $state(false);
  /** The phone layout (`app_info.mobile`): one panel at a time, see MobileRoom. */
  mobile = $state(false);
  /** Which side panel the phone layout has slid the content off (`left`: groups and
   * channels; `right`: the members). */
  mobilePanel = $state<'none' | 'left' | 'right'>('none');
  columns: Layout = $derived(
    this.mobile
      ? mobileLayout(this.viewportW, limits)
      : computeLayout(this.viewportW, this.sidebarWidth, this.membersWidth, this.membersOpen, this.membersAnim, limits),
  );

  constructor(private app: App) {}

  toggleMembers() {
    if (this.mobile) {
      this.mobilePanel = this.mobilePanel === 'right' ? 'none' : 'right';
      return;
    }
    this.membersOpen = !this.membersOpen;
    this.app.settings.members_width = this.membersOpen ? this.membersWidth : 0;
    this.app.saveSettings();
  }
}
