import type { ChatMessage, FriendList, RoomEvent, StreamInfo } from '../types';

/** What other areas plug into the app's logic (set once from App.svelte), so this module
 *  imports none of them. */
export const hooks: {
  messageAlert?: (room: string, message: ChatMessage) => void;
  markRead?: (room: string) => void;
  windowActivated?: (active: boolean) => void;
  /** A group was dropped (deleted, left or kicked): closes what was open on it. */
  groupForgotten?: (id: string) => void;
  announceFriends?: (old: FriendList, list: FriendList) => void;
  onLoggedOut?: () => void;
  toast?: (kind: 'info' | 'success' | 'error', text: string) => void;
  dmLive?: () => boolean;
  /** Pictures attached in the composer, sent with the text (chatExtras' `sendPictures`):
   * true when there were. */
  sendPictures?: (room: string, text: string) => boolean;
  /** Starts editing a message of the open chat (chatExtras' `startEdit`). */
  startEdit?: (id: string) => void;
  /** Forwards live stage annotations (pings, lasers, stream/member stops) to stage.svelte.ts. */
  stageRoomEvent?: (room: string, event: RoomEvent) => void;
  accountLoaded?: () => void;
  chatSeen?: (room: string, at: number) => void;
  roomReconnected?: (id: string) => void;
  roomVisited?: (room: string) => void;
  openGifSearch?: (query: string) => void;
  streamAlert?: (room: string, stream: StreamInfo) => void;
  streamChanged?: (room: string, before: StreamInfo, stream: StreamInfo) => void;
  stageRoomGone?: (room: string) => void;
} = {};
