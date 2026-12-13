import type { ChatMessage } from '../types';

export type FriendsTab = 'Online' | 'All' | 'Pending' | 'Add';
export type Presence = { kind: 'live'; room: string; private: boolean } | { kind: 'online' } | { kind: 'offline' };

export type RightPanel = 'Full' | 'Rail' | 'Hidden';

export interface Layout {
  sidebar: number;
  right: RightPanel;
  rightW: number;
  content: number;
}

export interface LayoutLimits {
  sidebarMin: number;
  sidebarMax: number;
  membersMin: number;
  membersMax: number;
  railW: number;
  serverRailW: number;
}

export interface Pending {
  nonce: string;
  content: string;
  gif: ChatMessage['gif'];
  failed: string | null;
  replyTo: string | null;
  replyPing?: boolean;
}

export interface RoomChat {
  messages: ChatMessage[];
  hasMore: boolean;
  loading: boolean;
  loaded: boolean;
  pending: Pending[];
  total: number;
  limit: number;
}

export type ChatPicker = null | { kind: 'emoji' } | { kind: 'gif' } | { kind: 'reaction'; id: string };

export type UpdateStatus =
  { kind: 'checking' } | { kind: 'downloading'; version: string; fraction: number } | { kind: 'installing'; version: string } | { kind: 'settled' };
export type UpdateInstall = { kind: 'idle' } | { kind: 'downloading'; fraction: number } | { kind: 'opened' } | { kind: 'failed'; error: string };
export interface UpdateOffer {
  version: string;
  notes: string;
}

export interface RailPill {
  top: number;
  bottom: number;
  vtop: number;
  vbottom: number;
}

export interface RailTarget {
  top: number;
  bottom: number;
}

export interface Features {
  images: boolean;
  gifs: boolean;
  streams: boolean;
  camera?: boolean;
  passive?: boolean;
  layers?: boolean;
}
