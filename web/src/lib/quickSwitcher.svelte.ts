import { invoke } from './api';
import { openRoom } from './alerts.svelte';
import { chatSearch } from './chatSearch.svelte';
import { memory } from './chatMemory.svelte';
import { fold } from './chatText';
import { friends } from './friends.svelte';
import { inbox } from './inbox.svelte';
import { NAV, PAGE_INFO, type Page } from './settingsModel';
import { line } from './icons';
import { profile } from './profile.svelte';
import { settingsUi } from './settings.svelte';
import { stage } from './stage.svelte';
import { app, channelsOf } from './state.svelte';
import type { Friend, Group, GroupSummary } from './types';

export interface SwitchItem {
  key: string;
  kind: 'dm' | 'group' | 'channel' | 'stage' | 'live' | 'action';
  title: string;
  subtitle: string;
  words: string[];
  unread: number;
  mentions: number;
  muted: boolean;
  friend?: Friend;
  group?: GroupSummary;
  icon?: string;
  run: () => void;
}

export interface SwitchRow {
  item: SwitchItem;
  section: string | null;
}

const resultMax = 40;
const recentShown = 6;
const pageWords: Partial<Record<Page, string[]>> = {
  Account: ['conta', 'senha', 'sair', 'novidades'],
  Appearance: ['tema', 'cor', 'escuro', 'claro', 'oled'],
  Background: ['fundo', 'imagem', 'gif', 'klipy', 'efeitos', 'gradiente', 'vidro', 'wallpaper'],
  Interface: ['fonte', 'texto', 'tamanho', 'animações', 'densidade', 'estilo do chat', 'bandeja', 'iniciar com o windows'],
  Streaming: ['transmissão', 'qualidade', 'laser', 'ping', 'áudio'],
  Notifications: ['avisos', 'silenciados', 'não perturbe', 'barra de tarefas'],
  Sounds: ['som', 'volume', 'efeitos'],
  Shortcuts: ['atalhos', 'teclado', 'formatação']
};

function score(query: string, words: string[]): number {
  let best = 0;
  for (const raw of words) {
    const word = fold(raw);
    let points = 0;
    if (word === query) points = 120;
    else if (word.startsWith(query)) points = 100;
    else if (word.split(/[\s_-]+/).some((part) => part.startsWith(query))) points = 85;
    else if (word.includes(query)) points = 65;
    else {
      let at = 0;
      let gaps = 0;
      for (const char of query) {
        const next = word.indexOf(char, at);
        if (next < 0) {
          gaps = -1;
          break;
        }
        if (next > at) gaps += 1;
        at = next + 1;
      }
      if (gaps >= 0 && gaps <= 3) points = 40 - gaps * 5;
    }
    best = Math.max(best, points);
  }
  return best;
}

class QuickSwitcher {
  open = $state(false);
  query = $state('');
  chosen = $state(0);
  private version = $state(0);

  private items(): SwitchItem[] {
    void this.version;
    const items: SwitchItem[] = [];
    const entry = (room: string) => ({ unread: app.chat.unread[room] ?? 0, mentions: app.chat.mentions[room] ?? 0, muted: app.account.isMuted(room) });
    for (const friend of app.friends.list.friends) {
      const room = friend.dm_id;
      if (!room) continue;
      const user = friend.user;
      const [label] = app.friends.presenceLabel(app.friends.presence(friend), app.palette);
      items.push({ key: room, kind: 'dm', title: user.display_name, subtitle: `@${user.username} · ${label}`, words: [user.display_name, user.username], ...entry(room), friend, run: () => openRoom(room) });
    }
    for (const summary of app.account.groups) {
      items.push({ key: summary.id, kind: 'group', title: summary.name, subtitle: 'Grupo', words: [summary.name], unread: app.chat.groupUnread(summary.id), mentions: app.chat.groupMentions(summary.id), muted: app.account.isMuted(summary.id), group: summary, run: () => app.rooms.selectGroup(summary.id) });
      const group: Group | undefined = app.rooms.groupCache[summary.id] ?? (app.rooms.selected?.id === summary.id ? app.rooms.selected : undefined);
      if (!group) continue;
      for (const channel of channelsOf(group, false)) {
        const room = `${group.id}/${channel.id}`;
        items.push({ key: room, kind: 'channel', title: channel.name, subtitle: summary.name, words: [channel.name, `${summary.name} ${channel.name}`], ...entry(room), group: summary, run: () => openRoom(room) });
      }
      for (const channel of channelsOf(group, true)) {
        const open = () => {
          app.rooms.selectGroup(group.id);
          app.rooms.streamChannel[group.id] = channel.id;
          app.rooms.refreshStreams();
          app.rooms.showStage(true);
        };
        items.push({ key: `stage:${group.id}/${channel.id}`, kind: 'stage', title: channel.name, subtitle: `Transmissões · ${summary.name}`, words: [channel.name, `${summary.name} ${channel.name}`], unread: 0, mentions: 0, muted: false, group: summary, run: open });
      }
    }
    for (const [room, streams] of Object.entries(app.rooms.streams)) {
      for (const stream of streams) {
        if (stream.user_id === app.account.me()) continue;
        const place = app.friends.friendByDm(room) ? 'Só para você' : app.account.groupName(room);
        const friend = app.friends.friendByDm(room);
        const watch = () => {
          app.rooms.selectGroup(room);
          if (!friend) app.rooms.showStage(true);
          stage.watch.start(stream.user_id);
        };
        items.push({ key: `live:${stream.user_id}`, kind: 'live', title: `Assistir ${stream.display_name}`, subtitle: place, words: [stream.display_name, 'assistir', 'ao vivo'], unread: 0, mentions: 0, muted: false, friend, icon: line.LIVE, run: watch });
      }
    }
    items.push(...this.actions());
    return items;
  }

  private actions(): SwitchItem[] {
    const action = (key: string, title: string, subtitle: string, icon: string, run: () => void, ...more: string[]): SwitchItem => ({ key, kind: 'action', title, subtitle, words: [title, ...more], unread: 0, mentions: 0, muted: false, icon, run });
    const list = [
      action('settings', 'Configurações', 'Abrir as configurações do app', line.GEAR, () => settingsUi.toggle(), 'ajustes', 'opções', 'tema'),
      action('profile', 'Editar perfil', 'Nome, foto, borda e tema', line.USER_CHECK, () => profile.openProfile(), 'foto', 'avatar', 'borda', 'placa', 'astrolabio'),
      action('inbox', 'Caixa de entrada', 'Menções e mensagens salvas', line.INBOX, () => (inbox.open = true), 'menções', 'salvas'),
      action('friend', 'Adicionar amigo', 'Mandar um pedido de amizade', line.USER_PLUS, () => {
        app.rooms.showFriends();
        friends.setTab('Add');
      }),
      action('group', 'Criar ou entrar em um grupo', 'Usar um código de convite', line.PLUS, () => friends.openCreateGroup(), 'convite'),
      app.account.dndOn()
        ? action('dnd', 'Desligar o Não perturbe', 'Os avisos voltam ao normal', line.bell, () => app.account.setDnd(false), 'silencio', 'notificações')
        : action('dnd', 'Não perturbe por 1 hora', 'Sem sons nem avisos', line.moon, () => app.account.setDnd(60), 'silencio', 'notificações', 'silenciar')
    ];
    if (Object.keys(app.chat.unread).length > 0) list.push(action('read-all', 'Marcar tudo como lido', 'Limpa todos os contadores', line.CHECK, () => app.chat.markAllRead(), 'limpar'));
    const room = app.rooms.openChatKey();
    if (room) {
      const muted = app.account.isMuted(room);
      list.push(action('chat-search', 'Buscar nesta conversa', 'Procurar nas mensagens daqui', line.SEARCH, () => chatSearch.show(room), 'procurar', 'pesquisar', 'mensagens'));
      list.push(action('mute', muted ? 'Reativar esta conversa' : 'Silenciar esta conversa', muted ? 'Os avisos daqui voltam' : 'Até você reativar', muted ? line.bell : line.bellOff, () => (muted ? app.account.unmuteRoom(room) : app.account.muteRoom(room, null))));
    }
    if (app.rooms.selected && !app.layout.mobile) list.push(action('share', app.rooms.sharing ? 'Parar de compartilhar a tela' : 'Compartilhar a tela', 'Nesta conversa', line.SHARE, () => stage.share.toggle(), 'transmitir'));
    if (app.rooms.sharing && !app.layout.mobile) {
      list.push(action('share-adjust', 'Ajustar transmissão ao vivo', 'Trocar tela, qualidade, FPS ou áudio sem cair', line.GEAR, () => stage.share.openLiveModal(), 'resolução', 'fps', 'monitor', 'áudio'));
      list.push(action('share-mute', stage.share.audioMuted ? 'Ativar som da transmissão' : 'Silenciar som da transmissão', 'Alterna o áudio enviado na live', line.bellOff, () => stage.share.toggleLiveAudioMute(), 'mutar', 'áudio'));
    }
    for (const page of NAV.flatMap(([, pages]) => pages)) {
      const [, label, detail] = PAGE_INFO[page];
      list.push(action(`page:${page}`, `Configurações: ${label}`, detail, line.GEAR, () => {
        if (!app.dialogs.settingsOpen) settingsUi.toggle();
        settingsUi.openPage(page);
      }, label, ...(pageWords[page] ?? [])));
    }
    return list;
  }

  rows = $derived.by((): SwitchRow[] => {
    if (!this.open) return [];
    const all = this.items();
    const raw = this.query.trim();
    if (!raw) return this.starting(all);
    const prefix = '#@>'.includes(raw[0]) ? raw[0] : '';
    const query = fold(raw.slice(prefix.length).trim());
    const allowed = (item: SwitchItem) => (prefix === '#' ? item.kind === 'channel' || item.kind === 'stage' : prefix === '@' ? item.kind === 'dm' : prefix === '>' ? item.kind === 'action' : true);
    const recent = memory.recent;
    const ranked: { item: SwitchItem; points: number }[] = [];
    for (const item of all) {
      if (!allowed(item)) continue;
      const base = query ? score(query, item.words) : 1;
      if (base === 0) continue;
      const place = recent.indexOf(item.key);
      ranked.push({ item, points: base + (place >= 0 ? 12 - place : 0) + (item.unread > 0 ? 4 : 0) });
    }
    ranked.sort((a, b) => b.points - a.points || a.item.title.localeCompare(b.item.title));
    return ranked.slice(0, resultMax).map(({ item }, i) => ({ item, section: i === 0 ? 'Resultados' : null }));
  });

  private starting(all: SwitchItem[]): SwitchRow[] {
    const rows: SwitchRow[] = [];
    const add = (section: string, items: SwitchItem[]) => items.forEach((item, i) => rows.push({ item, section: i === 0 ? section : null }));
    const rooms = all.filter((item) => item.kind === 'dm' || item.kind === 'channel');
    const unread = rooms.filter((item) => item.unread > 0 && (!item.muted || item.mentions > 0)).sort((a, b) => b.mentions - a.mentions || b.unread - a.unread);
    add('Não lidas', unread);
    add('Ao vivo', all.filter((item) => item.kind === 'live'));
    const taken = new Set(unread.map((item) => item.key));
    const open = app.rooms.openChatKey();
    const recent = memory.recent.filter((key) => key !== open && !taken.has(key)).map((key) => rooms.find((item) => item.key === key)).filter((item): item is SwitchItem => !!item);
    add('Recentes', recent.slice(0, recentShown));
    add('Ações', all.filter((item) => item.kind === 'action' && !item.key.startsWith('page:')));
    return rows;
  }

  show() {
    this.query = '';
    this.chosen = 0;
    this.open = true;
    const missing = app.account.groups.filter((g) => !app.rooms.groupCache[g.id]);
    for (const group of missing) {
      void invoke<Group>('api_group', { id: group.id }).then((loaded) => {
        app.rooms.groupLoaded(loaded);
        this.version += 1;
      }).catch(() => {});
    }
  }

  close() {
    this.open = false;
  }

  toggle() {
    if (this.open) this.close();
    else this.show();
  }

  move(by: number) {
    const count = this.rows.length;
    if (count > 0) this.chosen = (Math.min(this.chosen, count - 1) + by + count) % count;
  }

  pick(index: number) {
    const row = this.rows[index];
    if (!row) return;
    this.close();
    row.item.run();
  }
}

export const quickSwitcher = new QuickSwitcher();
