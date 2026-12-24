// Group administration: the invite dialog, group settings (icon, name, delete, roles), the
// channel editor and the member menu. A port of crates/app/src/ui/{invite,group_settings,
// channels}.rs, `member_role_menu` of members.rs and the group methods of main.rs
// (`create_invite`, `set_member_role`, `kick_member`, `rename_selected_group`, ...).
// The fields `SealScreenApp` keeps for them live here; `app` keeps the dialogs' open flags
// and animations (`invite_menu_open`, `group_settings_open`, `member_menu`, ...).

import { untrack } from 'svelte';
import { invoke } from './api';
import { animating, approach, onFrame } from './anim.svelte';
import { app, friendly, hooks } from './state.svelte';
import { inviteLink } from './server';
import { motionSpeed } from './theme';
import type { Channel, Group, Role } from './types';

/** How long the server keeps a code working. */
export const VALID_SECONDS = 24 * 3600;
/** Most people a group holds (the server's limit). */
export const GROUP_MAX = 25;
/** How long the copy button says "Copiado!". */
export const COPIED_SECONDS = 1.6;
/** The swap between "Copiar" and "Copiado!". */
export const SWAP_SECONDS = 0.2;

export const CHANNEL_NAME_MAX = 32;
export const ROLE_NAME_MAX = 24;

/** Colors offered for roles. */
export const ROLE_COLORS = [0x1abc9c, 0x2ecc71, 0x3498db, 0x9b59b6, 0xe91e63, 0xf1c40f, 0xe67e22, 0xe74c3c, 0x95a5a6, 0x607d8b];

export type SettingsTab = 'overview' | 'roles';
export type ToastKind = 'info' | 'success' | 'error';

/** The dialog that creates a channel or edits one. */
export interface ChannelEditor {
  group_id: string;
  /** The channel being edited; null while creating one. */
  channel_id: string | null;
  stream: boolean;
  restricted: boolean;
  roles: string[];
  delete_armed: boolean;
  anim: number;
}

/** The role form in group settings: a new role, or the one being edited. */
export interface RoleEditor {
  editing: string | null;
  color: number | null;
  delete_armed: string | null;
}

/** Roles in the order they were created. */
export function rolesOf(group: Group): Role[] {
  return [...group.roles].sort((a, b) => a.position - b.position);
}

/** Spaces collapsed like the server does. */
export function cleanName(value: string): string {
  return value.split(/\s+/).filter(Boolean).join(' ');
}

/** "1 uso", "3 usos". */
export function usesLabel(n: number): string {
  return n === 1 ? '1 uso' : `${n} usos`;
}

/** How long a code made `age` seconds ago still works, as the hint says it; null once expired. */
export function validity(age: number): string | null {
  const left = VALID_SECONDS - age;
  if (left < 0) return null;
  const hours = Math.ceil(left / 3600);
  if (hours >= 24) return 'O link vale por 24 horas';
  if (hours >= 2) return `O link vale por mais ${hours} horas`;
  return 'O link vale por menos de 1 hora';
}

/** Tooltip for a channel that only some roles may talk in. */
export function restrictedTip(channel: Channel): string {
  return channel.kind === 'stream' ? 'Só alguns cargos podem transmitir aqui' : 'Só alguns cargos podem mandar mensagens aqui';
}

/** Toasts: the app's toast layer replaces this (`setToastHandler`); until then it only logs. */
let toastHandler: (kind: ToastKind, text: string) => void = (kind, text) => {
  window.dispatchEvent(new CustomEvent('seal:toast', { detail: { kind, text } }));
  if (kind === 'error') console.error('[toast]', text);
};
export function setToastHandler(handler: (kind: ToastKind, text: string) => void) {
  toastHandler = handler;
}

async function writeClipboard(text: string) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const area = document.createElement('textarea');
    area.value = text;
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    try {
      document.execCommand('copy');
    } catch {
      /* nothing else to try */
    }
    area.remove();
  }
}

class GroupAdmin {
  // ---- invite (`SealScreenApp::invite_code`, `invite_uses`, `InviteState`)
  invite_code = $state<string | null>(null);
  invite_uses = $state(1);
  /** The code being made: for which group, with how many uses. */
  invite_asked = $state<{ group: string; uses: number } | null>(null);
  /** When the shown code was made (ms), and how many uses it allows. */
  invite_made_at = $state<{ at: number; uses: number } | null>(null);
  /** When the code was copied last (ms). */
  invite_copied = $state<number | null>(null);
  /** When the number of uses last changed (ms), and which way (1 up, -1 down). */
  invite_stepped = $state<{ at: number; way: number } | null>(null);

  // ---- group settings
  group_settings_tab = $state<SettingsTab>('overview');
  group_rename = $state('');
  group_delete_confirm = $state(false);
  role_editor = $state<RoleEditor>({ editing: null, color: null, delete_armed: null });
  role_name = $state('');
  /** Bumped to give the role / rename field the keyboard (`set_field`). */
  focus_role = $state(0);
  focus_rename = $state(0);

  // ---- channel editor
  channel_editor = $state<ChannelEditor | null>(null);
  channel_name = $state('');

  // ---- member menu
  member_menu_x = $state(0);
  member_menu_y = $state(0);
  member_kick_confirm = $state(false);

  /** Group a group's channels/roles live in: the open one, else the cache. */
  groupById(id: string): Group | null {
    if (app.rooms.selected?.id === id) return app.rooms.selected;
    return app.rooms.groupCache[id] ?? null;
  }

  toast(kind: ToastKind, text: string) {
    toastHandler(kind, text);
  }

  /** Runs a group management call in the background and reports it as a toast (`group_action`). */
  async groupAction(done: string, job: () => Promise<unknown>) {
    try {
      await job();
      if (done) this.toast('success', done);
    } catch (e) {
      this.toast('error', String(e));
    }
  }

  // ------------------------------------------------------------------ frames

  step(dt: number) {
    const m = motionSpeed(app.settings);
    if (this.channel_editor) this.channel_editor.anim = approach(this.channel_editor.anim, 1, 16, dt, m);
  }

  // ------------------------------------------------------------------ invite

  /** Opens or closes the invite dialog (the sidebar's and the header's "Convidar"). */
  toggleInvite() {
    const members = app.rooms.selected?.members.length ?? 0;
    const remaining = Math.max(GROUP_MAX - members, 1);
    this.invite_uses = Math.min(Math.max(this.invite_uses, 1), remaining);
    app.dialogs.inviteMenuOpen = !app.dialogs.inviteMenuOpen;
    app.dialogs.memberMenu = null;
  }

  /** A new code arrived: copied at once, and shown in the dialog when it is for the open group. */
  inviteLink(): string | null {
    return this.invite_code && app.info.server ? inviteLink(app.info.server, this.invite_code) : this.invite_code;
  }

  inviteMade(code: string) {
    void writeClipboard(app.info.server ? inviteLink(app.info.server, code) : code);
    const asked = this.invite_asked;
    this.invite_asked = null;
    const here = asked == null || app.rooms.selected?.id === asked.group;
    if (here) {
      const now = performance.now();
      this.invite_made_at = { at: now, uses: asked ? asked.uses : this.invite_uses };
      this.invite_copied = now;
      this.invite_code = code;
      this.redrawAt(COPIED_SECONDS);
    }
    // The dialog's button says it was copied; closed meanwhile, a toast does.
    if (!(here && app.dialogs.inviteMenuOpen)) this.toast('success', 'Convite criado e copiado para a área de transferência.');
  }

  /** `redraw_at`: a frame once the "Copiado!" hold is over. */
  private redrawAt(seconds: number) {
    setTimeout(animating, seconds * 1000 + 20);
  }

  generateInvite() {
    if (this.invite_asked) return;
    // People may have joined since the limit was picked.
    const members = app.rooms.selected?.members.length ?? 0;
    const remaining = Math.max(GROUP_MAX - members, 1);
    this.invite_uses = Math.min(Math.max(this.invite_uses, 1), remaining);
    this.createInvite();
  }

  private createInvite() {
    const group = app.rooms.selected;
    if (!group) return;
    const uses = this.invite_uses;
    // The invite dialog stays open, to show the code once it arrives.
    this.invite_asked = { group: group.id, uses };
    invoke<string>('api_invite_code', { group: group.id, uses }).then(
      (code) => this.inviteMade(code),
      (e) => {
        this.invite_asked = null;
        app.account.error = String(e);
      },
    );
  }

  copyInvite() {
    const code = this.inviteLink();
    if (!code) return;
    void writeClipboard(code);
    const now = performance.now();
    // Copied again while it still says so: it keeps saying so, for longer.
    const saying = this.invite_copied != null && (now - this.invite_copied) / 1000 < COPIED_SECONDS;
    this.invite_copied = saying ? now - SWAP_SECONDS * 1000 : now;
    this.redrawAt(COPIED_SECONDS);
    animating();
  }

  stepInviteUses(by: number, max: number) {
    const uses = Math.min(Math.max(this.invite_uses, 1), max);
    const next = Math.min(Math.max(uses + by, 1), max);
    if (next !== uses) {
      this.invite_uses = next;
      this.invite_stepped = { at: performance.now(), way: Math.sign(by) };
      animating();
    }
  }

  // ------------------------------------------------------------------ group settings

  /** The signed-in user owns the open group. */
  isOwner(): boolean {
    const group = app.rooms.selected;
    return !!group && (group.owner_id === app.account.me() || app.account.myRole() === 'owner');
  }

  openGroupSettings() {
    const group = app.rooms.selected;
    if (!group) return;
    this.group_rename = group.name;
    this.group_delete_confirm = false;
    app.dialogs.groupSettingsOpen = true;
    app.dialogs.groupSettingsAnim = 0;
    this.group_settings_tab = 'overview';
    this.role_editor = { editing: null, color: null, delete_armed: null };
    this.role_name = '';
    this.focus_rename++;
    animating();
  }

  closeGroupSettings() {
    app.dialogs.groupSettingsOpen = false;
    this.group_delete_confirm = false;
    blurDialogField();
  }

  setSettingsTab(tab: SettingsTab) {
    this.group_settings_tab = tab;
    this.group_delete_confirm = false;
    this.role_editor.delete_armed = null;
    if (tab === 'overview') this.focus_rename++;
    else this.focus_role++;
    animating();
  }

  /** Picks an image, center-crops it to a square icon and uploads it (`choose_group_icon`). */
  chooseGroupIcon() {
    const group = app.rooms.selected;
    if (!group) return;
    const groupId = group.id;
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/png,image/jpeg,image/webp,image/gif,image/bmp';
    input.onchange = async () => {
      const file = input.files?.[0];
      if (!file) return;
      try {
        const bitmap = await createImageBitmap(file);
        const side = Math.min(bitmap.width, bitmap.height);
        const canvas = document.createElement('canvas');
        canvas.width = 128;
        canvas.height = 128;
        const ctx = canvas.getContext('2d')!;
        ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(bitmap, (bitmap.width - side) / 2, (bitmap.height - side) / 2, side, side, 0, 0, 128, 128);
        bitmap.close();
        const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'));
        if (!blob) throw new Error('imagem inválida');
        const png = Array.from(new Uint8Array(await blob.arrayBuffer()));
        // Missing in crates/desktop: `api_update_group_icon(group: String, png: Vec<u8>)`.
        await invoke('api_update_group_icon', { group: groupId, png });
        this.toast('success', 'Ícone do grupo atualizado.');
      } catch (e) {
        this.toast('error', `Não foi possível trocar o ícone: ${e}`);
      }
    };
    input.click();
  }

  renameSelectedGroup() {
    const name = cleanName(this.group_rename);
    const group = app.rooms.selected;
    if (!group) return;
    if (!name || name === group.name) return;
    const [groupId, iconVersion] = [group.id, group.icon_version];
    this.applyGroupUpdate(groupId, name, iconVersion);
    void this.groupAction('Nome do grupo atualizado.', () => invoke('api_rename_group', { group: groupId, name }));
  }

  /** `apply_group_update`: the new name wherever a copy of the group lives. */
  private applyGroupUpdate(id: string, name: string, iconVersion: number) {
    app.account.groups = app.account.groups.map((g) => (g.id === id ? { ...g, name, icon_version: iconVersion } : g));
    app.rooms.editGroup(id, (g) => {
      g.name = name;
      g.icon_version = iconVersion;
    });
  }

  deleteSelectedGroup() {
    const group = app.rooms.selected;
    if (!group) return;
    const [groupId, name] = [group.id, group.name];
    app.dialogs.groupSettingsOpen = false;
    this.group_delete_confirm = false;
    app.rooms.forgetGroup(groupId);
    void this.groupAction(`Grupo "${name}" excluído.`, () => invoke('api_delete_group', { group: groupId }));
  }

  // ------------------------------------------------------------------ channel dialog

  openChannelEditor(stream: boolean, channelId: string | null = null) {
    const group = app.rooms.selected;
    if (!group || group.kind === 'dm') return;
    const channel = channelId ? group.channels.find((c) => c.id === channelId) : undefined;
    this.channel_name = channel?.name ?? '';
    this.channel_editor = {
      group_id: group.id,
      stream: channel ? channel.kind === 'stream' : stream,
      restricted: channel?.restricted ?? false,
      roles: channel ? [...channel.roles] : [],
      channel_id: channel?.id ?? null,
      delete_armed: false,
      anim: 0,
    };
    app.dialogs.memberMenu = null;
    animating();
  }

  closeChannelEditor() {
    this.channel_editor = null;
    blurDialogField();
  }

  saveChannel() {
    const editor = this.channel_editor;
    if (!editor) return;
    const name = cleanName(this.channel_name);
    if (!name) return;
    const { group_id: groupId, stream, restricted } = editor;
    const roles = restricted ? [...editor.roles] : [];
    const channelId = editor.channel_id;
    if (channelId) {
      // The room event brings the change to everyone; show it here right away.
      app.rooms.editGroup(groupId, (g) => {
        g.channels = g.channels.map((c) => (c.id === channelId ? { ...c, name, restricted, roles } : c));
      });
      void this.groupAction('', () => invoke('api_update_channel', { group: groupId, channel: channelId, name, restricted, roles }));
    } else {
      const kind = stream ? 'stream' : 'text';
      invoke<Channel>('api_create_channel', { group: groupId, kind, name, restricted, roles }).then(
        (channel) => this.channelCreated(groupId, channel, null),
        (e) => this.channelCreated(groupId, null, friendly(String(e))),
      );
    }
    this.closeChannelEditor();
  }

  private channelCreated(groupId: string, channel: Channel | null, error: string | null) {
    if (!channel) {
      this.toast('error', error ?? '');
      return;
    }
    app.rooms.editGroup(groupId, (g) => {
      if (!g.channels.some((c) => c.id === channel.id)) g.channels = [...g.channels, channel];
    });
    if (app.rooms.selected?.id === groupId) app.rooms.openChannel(channel.id);
  }

  deleteEditedChannel() {
    const editor = this.channel_editor;
    if (!editor) return;
    if (!editor.delete_armed) {
      editor.delete_armed = true;
      return;
    }
    const { group_id: groupId, channel_id: channelId } = editor;
    if (!channelId) return;
    const name = this.channel_name;
    this.closeChannelEditor();
    void this.groupAction(`Canal "${cleanName(name)}" excluído.`, () => invoke('api_delete_channel', { group: groupId, channel: channelId }));
  }

  // ------------------------------------------------------------------ roles

  editRole(roleId: string) {
    const role = app.rooms.selected?.roles.find((r) => r.id === roleId);
    if (!role) return;
    this.role_name = role.name;
    this.role_editor.color = role.color;
    this.role_editor.editing = role.id;
    this.role_editor.delete_armed = null;
    this.focus_role++;
  }

  cancelRoleEdit() {
    this.role_editor.editing = null;
    this.role_editor.color = null;
    this.role_name = '';
  }

  saveRole() {
    const name = cleanName(this.role_name);
    const groupId = app.rooms.selected?.id;
    if (!groupId) return;
    if (!name) return;
    if (['admin', 'dono'].includes(name.toLowerCase())) {
      this.toast('error', `"${name}" já é um cargo do grupo.`);
      return;
    }
    const color = this.role_editor.color;
    const roleId = this.role_editor.editing;
    if (roleId) {
      app.rooms.editGroup(groupId, (g) => {
        g.roles = g.roles.map((r) => (r.id === roleId ? { ...r, name, color } : r));
      });
      void this.groupAction('', () => invoke('api_update_role', { group: groupId, role: roleId, name, color }));
    } else {
      void this.groupAction(`Cargo "${name}" criado.`, () => invoke('api_create_role', { group: groupId, name, color }));
    }
    this.cancelRoleEdit();
  }

  deleteRole(roleId: string) {
    if (this.role_editor.delete_armed !== roleId) {
      this.role_editor.delete_armed = roleId;
      return;
    }
    const group = app.rooms.selected;
    if (!group) return;
    const groupId = group.id;
    const name = group.roles.find((r) => r.id === roleId)?.name ?? '';
    this.role_editor.delete_armed = null;
    if (this.role_editor.editing === roleId) this.cancelRoleEdit();
    app.rooms.editGroup(groupId, (g) => {
      g.roles = g.roles.filter((r) => r.id !== roleId);
      g.members = g.members.map((m) => ({ ...m, roles: m.roles.filter((r) => r !== roleId) }));
      g.channels = g.channels.map((c) => ({ ...c, roles: c.roles.filter((r) => r !== roleId) }));
    });
    void this.groupAction(`Cargo "${name}" excluído.`, () => invoke('api_delete_role', { group: groupId, role: roleId }));
  }

  /** Gives or takes a custom role (member menu). */
  toggleMemberRole(userId: string, roleId: string) {
    const group = app.rooms.selected;
    if (!group) return;
    const groupId = group.id;
    const member = group.members.find((m) => m.id === userId);
    if (!member) return;
    const roles = member.roles.includes(roleId) ? member.roles.filter((r) => r !== roleId) : [...member.roles, roleId];
    app.rooms.editGroup(groupId, (g) => {
      g.members = g.members.map((m) => (m.id === userId ? { ...m, roles } : m));
    });
    void this.groupAction('', () => invoke('api_set_member_roles', { group: groupId, user: userId, roles }));
  }

  /** Custom roles of a member, as (name, color) in role order. */
  memberRoleTags(group: Group, roles: string[]): [string, number | null][] {
    return rolesOf(group)
      .filter((r) => roles.includes(r.id))
      .map((r) => [r.name, r.color]);
  }

  // ------------------------------------------------------------------ members

  /** Right click on a member's row (`members.rs`): opens the menu when there is anything to do. */
  openMemberMenu(event: MouseEvent, userId: string) {
    const group = app.rooms.selected;
    const member = group?.members.find((m) => m.id === userId);
    if (!group || !member) return;
    const me = app.account.me();
    const canManage = group.owner_id === (me ?? '');
    const myRole = group.members.find((m) => m.id === me)?.role ?? '';
    const isMe = me === member.id;
    const manageable = !isMe && member.role !== 'owner' && (canManage || (myRole === 'admin' && member.role === 'member'));
    const givesRoles = myRole !== 'member' && group.roles.length > 0;
    if (!(manageable || givesRoles)) return;
    event.preventDefault();
    const menuH = 110 + (givesRoles ? 30 + 32 * group.roles.length : 0);
    const [width, edge] = [230, 8];
    this.member_menu_x = Math.min(Math.max(event.clientX, edge), Math.max(app.layout.viewportW - width - edge, edge));
    this.member_menu_y = Math.min(Math.max(event.clientY, edge), Math.max(app.layout.viewportH - menuH - edge, edge));
    app.dialogs.memberMenu = userId;
    app.dialogs.memberMenuAnim = 0;
    this.member_kick_confirm = false;
    app.dialogs.inviteMenuOpen = false;
    animating();
  }

  setMemberRole(userId: string, role: 'admin' | 'member') {
    const group = app.rooms.selected;
    if (!group) return;
    const groupId = group.id;
    app.dialogs.memberMenu = null;
    invoke('api_update_member', { group: groupId, user: userId, role }).then(
      () => this.applyMemberRole(groupId, userId, role),
      (e) => (app.account.error = String(e)),
    );
  }

  private applyMemberRole(groupId: string, userId: string, role: string) {
    app.rooms.editGroup(groupId, (g) => {
      g.members = g.members.map((m) => (m.id === userId ? { ...m, role } : m));
    });
    if (app.account.me() === userId) app.account.groups = app.account.groups.map((g) => (g.id === groupId ? { ...g, role } : g));
  }

  kickMember(userId: string, name: string) {
    const groupId = app.rooms.selected?.id;
    if (!groupId) return;
    app.dialogs.memberMenu = null;
    this.member_kick_confirm = false;
    // The room also broadcasts member.removed; removing now keeps the list snappy.
    app.rooms.editGroup(groupId, (g) => (g.members = g.members.filter((m) => m.id !== userId)));
    void this.groupAction(`${name} foi removido do grupo.`, () => invoke('api_remove_member', { group: groupId, user: userId }));
  }

  // ------------------------------------------------------------------ keys

  /** Escape and Enter for the dialogs, in `on_key_down`'s order; true when one took the key. */
  onKey(e: KeyboardEvent): boolean {
    if (e.key === 'Escape') {
      if (app.dialogs.createGroupOpen) return false;
      if (this.channel_editor) this.closeChannelEditor();
      else if (app.dialogs.groupSettingsOpen && app.rooms.selected) {
        if (this.role_editor.editing) this.cancelRoleEdit();
        else this.closeGroupSettings();
      } else if (app.dialogs.inviteMenuOpen && !app.dialogs.settingsOpen && !app.dialogs.profileOpen) app.dialogs.inviteMenuOpen = false;
      else if (app.dialogs.memberMenu != null && !app.dialogs.settingsOpen && !app.dialogs.profileOpen) app.dialogs.memberMenu = null;
      else return false;
      return true;
    }
    if (e.key === 'Enter' && !e.shiftKey && !app.dialogs.profileOpen && !app.dialogs.settingsOpen) {
      if (this.channel_editor) this.saveChannel();
      else if (app.dialogs.groupSettingsOpen && app.rooms.selected) {
        if (this.group_settings_tab === 'roles') this.saveRole();
        else this.renameSelectedGroup();
      } else return false;
      return true;
    }
    return false;
  }
}

/** Gives the keyboard back (`set_field(idle_field())`): the dialog's field loses it. */
function blurDialogField() {
  const el = document.activeElement;
  if (el instanceof HTMLElement && el.closest('[data-group-dialog]')) el.blur();
}

export const groupAdmin = new GroupAdmin();

// A group that goes away (deleted, left, kicked) takes its open channel editor and settings along.
hooks.groupForgotten = (id) => {
  if (groupAdmin.channel_editor?.group_id === id) groupAdmin.closeChannelEditor();
  if (app.dialogs.groupSettingsOpen && app.rooms.selected?.id === id) groupAdmin.closeGroupSettings();
};

// Step the channel editor's fade, and the keys.
onFrame((dt) => groupAdmin.step(dt));
addEventListener(
  'keydown',
  (e) => {
    if (groupAdmin.onKey(e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  },
  { capture: true },
);

// What `apply_channels` / `apply_roles` / `channels_changed` do after a group's lists
// change: a role being edited that is gone cancels its edit, a channel dialog on a channel
// that is gone closes, the open chat follows the channels.
$effect.root(() => {
  $effect(() => {
    const editing = groupAdmin.role_editor.editing;
    const group = app.rooms.selected;
    if (editing && group && !group.roles.some((r) => r.id === editing)) untrack(() => groupAdmin.cancelRoleEdit());
  });
  $effect(() => {
    const editor = groupAdmin.channel_editor;
    if (!editor) return;
    const group = app.rooms.selected?.id === editor.group_id ? app.rooms.selected : app.rooms.groupCache[editor.group_id];
    const id = editor.channel_id;
    if (!group || (id && !group.channels.some((c) => c.id === id))) untrack(() => groupAdmin.closeChannelEditor());
  });
  let channels: Channel[] | null = null;
  $effect(() => {
    const list = app.rooms.selected?.channels ?? null;
    if (list !== channels) {
      const first = channels === null;
      channels = list;
      if (!first) untrack(() => app.chat.syncRoom());
    }
  });
  // Each group has its own codes (`select_group` / `go_home` clear it).
  let lastGroup: string | null = null;
  $effect(() => {
    const id = app.rooms.selected?.id ?? null;
    if (id !== lastGroup) {
      lastGroup = id;
      untrack(() => (groupAdmin.invite_code = null));
    }
  });
});
