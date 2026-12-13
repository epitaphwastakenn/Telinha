// The Worker's data, as `sealscreen_cloud` serializes it.

export interface User {
  id: string;
  username: string;
  display_name: string;
  avatar_version: number;
  name_color: number | null;
  bio: string;
  decoration: string | null;
  nameplate: string | null;
  profile_theme: string | null;
  name_font: string | null;
  avatar_animated: number;
  banner_version: number;
  banner_color: number | null;
  banner_animated: number;
}

export interface Session {
  token: string;
  user: User;
  recovery_code: string | null;
}

export interface GroupSummary {
  id: string;
  name: string;
  role: string;
  icon_version: number;
}

export interface MutualGroup {
  id: string;
  name: string;
}

export interface Friend {
  user: User;
  dm_id: string | null;
  since: number;
  mutual_groups: MutualGroup[];
}

export interface FriendRequest {
  user: User;
}

export interface FriendList {
  friends: Friend[];
  incoming: FriendRequest[];
  outgoing: FriendRequest[];
}

export interface PendingInvite {
  id: string;
  name: string;
}

export interface GroupList {
  groups: GroupSummary[];
  invites: PendingInvite[];
}

export interface Member extends User {
  role: string;
  roles: string[];
}

export interface Channel {
  id: string;
  kind: string;
  name: string;
  position: number;
  restricted: boolean;
  roles: string[];
}

export interface Role {
  id: string;
  name: string;
  color: number | null;
  position: number;
}

export interface Group {
  id: string;
  name: string;
  owner_id: string;
  icon_version: number;
  kind: string;
  members: Member[];
  channels: Channel[];
  roles: Role[];
}

export interface Usage {
  month: string;
  reserved_bytes: number;
  images_bytes: number;
  images_count: number;
  images_cap: number;
}

export interface StreamInfo {
  user_id: string;
  display_name: string;
  session_id: string;
  video_track: string;
  audio_track: string | null;
  width: number;
  height: number;
  fps: number;
  bitrate_kbps: number;
  channel_id?: string | null;
  camera_only?: boolean;
  camera_session_id?: string | null;
  camera_track?: string | null;
  camera_width?: number | null;
  camera_height?: number | null;
  low?: { track: string; width: number; height: number; fps: number; bitrate_kbps: number } | null;
}

export interface ChatGif {
  url: string;
  width: number;
  height: number;
  title: string;
  sig?: string;
}

export interface GifResult {
  id: string;
  title: string;
  url: string;
  width: number;
  height: number;
  preview: string;
  preview_width: number;
  preview_height: number;
  sig: string;
}

export interface Reaction {
  emoji: string;
  users: string[];
}

export interface ChatImage {
  id: string;
  width: number;
  height: number;
  bytes: number;
  animated: boolean;
  recent: boolean;
  removed: boolean;
}

export interface ReplyPreview {
  author_id: string;
  author: User | null;
  content: string;
  gif: boolean;
  image: boolean;
}

export interface ChatMessage {
  id: string;
  author_id: string;
  author: User | null;
  content: string;
  gif: ChatGif | null;
  created_at: number;
  edited_at: number | null;
  reactions: Reaction[];
  nonce: string | null;
  reply_to: string | null;
  reply_ping: boolean;
  reply: ReplyPreview | null;
  image: ChatImage | null;
}

export interface MessagePage {
  messages: ChatMessage[];
  has_more: boolean;
  total: number;
  limit: number;
}

export interface RoomEvent {
  type: string;
  online: string[];
  streams: StreamInfo[];
  stream: StreamInfo | null;
  user_id: string | null;
  target: string | null;
  x?: number | null;
  y?: number | null;
  color?: number | null;
  style?: number | null;
  pts?: [number, number][] | null;
  stroke_id?: string | null;
  width?: number | null;
  done?: boolean | null;
  clear_all?: boolean | null;
  draw_locked?: boolean | null;
  allowed?: string[] | null;
  emoji?: string | null;
  gif?: ChatGif | null;
  cover?: number | null;
  cutout?: boolean | null;
  seconds?: number | null;
  speed?: number | null;
  viewers: Record<string, string>;
  watching?: Record<string, string[]> | null;
  display_name: string | null;
  role: string | null;
  avatar_version: number;
  name_color: number | null;
  bio: string | null;
  decoration: string | null;
  nameplate: string | null;
  profile_theme: string | null;
  name_font: string | null;
  avatar_animated: number;
  banner_version: number;
  banner_color: number | null;
  banner_animated: number;
  name: string | null;
  icon_version: number;
  message: ChatMessage | null;
  message_id: string | null;
  reactions: Reaction[] | null;
  trimmed: string[];
  total: number | null;
  channel_id: string | null;
  channels: Channel[] | null;
  roles: Role[] | null;
  member_roles: Record<string, string[]> | null;
}
