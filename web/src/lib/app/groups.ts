import type { Channel, Group, StreamInfo } from '../types';

/** Channels of one kind, in sidebar order. */
export function channelsOf(group: Group, stream: boolean): Channel[] {
  return group.channels.filter((c) => (c.kind === 'stream') === stream).sort((a, b) => a.position - b.position);
}

/** Stream channel a stream is live in; old streams belong to the first one. */
export function streamChannelOf(group: Group, stream: StreamInfo): string | null {
  return stream.channel_id ?? channelsOf(group, true)[0]?.id ?? null;
}

export const isDm = (g: Group) => g.kind === 'dm';

export const inGroup = (key: string, groupId: string) => key === groupId || key.startsWith(`${groupId}/`);
