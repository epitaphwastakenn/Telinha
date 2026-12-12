export class DialogStore {
  settingsOpen = $state(false);
  settingsAnim = $state(0);
  settingsPeekAnim = $state(0);
  profileOpen = $state(false);
  profileAnim = $state(0);
  shareOpen = $state(false);
  shareModalAnim = $state(0);
  inviteMenuOpen = $state(false);
  inviteAnim = $state(0);
  groupSettingsOpen = $state(false);
  groupSettingsAnim = $state(0);
  createGroupOpen = $state(false);
  createGroupAnim = $state(0);
  memberMenu = $state<string | null>(null);
  memberMenuAnim = $state(0);
  friendMenu = $state<string | null>(null);
  friendMenuAnim = $state(0);
  changelogAnim = $state(0);
}
