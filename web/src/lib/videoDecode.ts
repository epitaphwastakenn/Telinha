// Your own preview arrives from Rust as H.264 access units (Annex B, one per message) and
// is decoded here on the GPU with WebCodecs, into an ImageBitmap for the stage (and for
// the picture-in-picture window, which has a decoder of its own on a channel of its own).

import { Channel } from '@tauri-apps/api/core';
import { invoke } from './api';

/** One stream's decoder. */
export interface Decoder {
  /** An access unit. */
  push(data: ArrayBuffer): void;
  close(): void;
}

/** Whether an access unit holds an IDR slice (NAL type 5), so it can start decoding. */
function isKeyframe(data: Uint8Array): boolean {
  for (let i = 0; i + 3 < data.length; i++) {
    if (data[i] === 0 && data[i + 1] === 0 && (data[i + 2] === 1 || (data[i + 2] === 0 && data[i + 3] === 1))) {
      const start = data[i + 2] === 1 ? i + 3 : i + 4;
      const type = data[start] & 0x1f;
      if (type === 5) return true;
      i = start;
    }
  }
  return false;
}

/** The `avc1` codec string of the SPS in an access unit (profile, constraints, level). */
function codecOf(data: Uint8Array): string | null {
  for (let i = 0; i + 6 < data.length; i++) {
    if (data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1 && (data[i + 3] & 0x1f) === 7) {
      const hex = (n: number) => n.toString(16).padStart(2, '0');
      return `avc1.${hex(data[i + 4])}${hex(data[i + 5])}${hex(data[i + 6])}`;
    }
  }
  return null;
}

export type Picture = ImageBitmap | MediaStream;

interface FrameTrack extends MediaStreamTrack {
  readonly writable: WritableStream<VideoFrame>;
}

type FrameTrackMaker = new (init: { kind: 'video' }) => FrameTrack;

function framePlayer(show: (picture: Picture) => void) {
  const maker = (globalThis as unknown as { MediaStreamTrackGenerator?: FrameTrackMaker }).MediaStreamTrackGenerator;
  if (!maker) return null;
  const track = new maker({ kind: 'video' });
  const writer = track.writable.getWriter();
  let shown = false;
  return {
    write(frame: VideoFrame) {
      writer.write(frame).catch(() => frame.close());
      if (shown) return;
      shown = true;
      show(new MediaStream([track]));
    },
    stop() {
      track.stop();
      writer.close().catch(() => {});
    },
  };
}

/** Decodes `user`'s H.264 stream. `show` gets a stream once, which a `<video>` plays with
 *  no copies, or each frame (to own and close) where the browser cannot make one. */
export function h264Decoder(user: string, show: (picture: Picture) => void, counted: () => void = () => {}): Decoder {
  let decoder: VideoDecoder | null = null;
  let waitingKey = true;
  let timestamp = 0;
  let closed = false;
  const player = framePlayer(show);
  let currentCodec: string | null = null;
  let lastAsk = -Infinity;
  const askKeyframe = () => {
    waitingKey = true;
    const now = performance.now();
    if (now - lastAsk < 1500) return;
    lastAsk = now;
    void invoke('watch_keyframe', { user }).catch(() => {});
  };
  const release = () => {
    const old = decoder;
    decoder = null;
    currentCodec = null;
    try {
      if (old && old.state !== 'closed') old.close();
    } catch {
      // Already gone.
    }
  };
  const make = (codec: string) => {
    release();
    decoder = new VideoDecoder({
      output: (frame) => {
        counted();
        if (player) return player.write(frame);
        void createImageBitmap(frame).then((bitmap) => {
          frame.close();
          if (closed) return bitmap.close();
          show(bitmap);
        }, () => frame.close());
      },
      error: () => {
        decoder = null;
        currentCodec = null;
        askKeyframe();
      },
    });
    decoder.configure({ codec, optimizeForLatency: true, hardwareAcceleration: 'prefer-hardware' });
    currentCodec = codec;
  };
  return {
    push(buffer) {
      const data = new Uint8Array(buffer);
      const key = isKeyframe(data);
      if (waitingKey && !key) {
        askKeyframe();
        return;
      }
      if (key) {
        const codec = codecOf(data);
        if (!decoder || decoder.state === 'closed') {
          if (!codec) return askKeyframe();
          make(codec);
        } else if (codec && codec !== currentCodec) make(codec);
        waitingKey = false;
      }
      if (!decoder || decoder.state !== 'configured') return askKeyframe();
      if (!key && decoder.decodeQueueSize > 2) {
        waitingKey = true;
        return;
      }
      // Frames are shown as they come; timestamps only need to grow.
      timestamp += 16_667;
      try {
        decoder.decode(new EncodedVideoChunk({ type: key ? 'key' : 'delta', timestamp, data }));
      } catch {
        decoder = null;
        currentCodec = null;
        askKeyframe();
      }
    },
    close() {
      closed = true;
      release();
      player?.stop();
    },
  };
}

/** The channel Rust sends a stream's video through, one access unit each. */
export function videoChannel(push: (data: ArrayBuffer) => void): Channel<ArrayBuffer> {
  const channel = new Channel<ArrayBuffer>();
  channel.onmessage = push;
  return channel;
}
