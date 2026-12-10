// Watched streams arrive from Rust as H.264 access units (Annex B, one per message) and
// are decoded here on the GPU with WebCodecs; the local preview of your own screen
// arrives as JPEG frames. Either way the result is an ImageBitmap for the stage (and for
// the picture-in-picture window, which has a decoder of its own on a channel of its own).

import { Channel } from '@tauri-apps/api/core';
import { invoke } from './api';

export interface FrameSink {
  /** A decoded frame; the sink owns (and closes) it. */
  frame(bitmap: ImageBitmap): void;
  /** The first frame of a connection was decoded (again after every reconnect). */
  first(): void;
}

/** One stream's decoder. */
export interface Decoder {
  /** An access unit (or a JPEG). */
  push(data: ArrayBuffer): void;
  /** A new connection starts: what was decoded so far no longer counts. */
  reset(): void;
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

/** Decodes `user`'s H.264 stream. */
export function h264Decoder(user: string, sink: FrameSink): Decoder {
  let decoder: VideoDecoder | null = null;
  let waitingKey = true;
  let shown = false;
  let timestamp = 0;
  /** Frames of a connection that ended are dropped. */
  let epoch = 0;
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
        const mine = epoch;
        void createImageBitmap(frame).then((bitmap) => {
          frame.close();
          if (mine !== epoch) return bitmap.close();
          sink.frame(bitmap);
          if (!shown) {
            shown = true;
            sink.first();
          }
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
    reset() {
      // The connection dropped and came back: its parameter sets and keyframe are new, and
      // its first frame is announced again (the room is told once, Rust sees to that).
      epoch++;
      release();
      shown = false;
      lastAsk = -Infinity;
      askKeyframe();
    },
    close() {
      epoch++;
      release();
    },
  };
}

/** Shows the JPEG frames of the local preview. */
export function jpegFrames(sink: FrameSink): Decoder {
  let shown = false;
  let busy = false;
  let closed = false;
  return {
    push(buffer) {
      // A frame still decoding drops the next one rather than piling them up.
      if (busy || closed) return;
      busy = true;
      void createImageBitmap(new Blob([buffer], { type: 'image/jpeg' })).then(
        (bitmap) => {
          busy = false;
          if (closed) return bitmap.close();
          sink.frame(bitmap);
          if (!shown) {
            shown = true;
            sink.first();
          }
        },
        () => (busy = false),
      );
    },
    reset() {
      shown = false;
    },
    close() {
      closed = true;
    },
  };
}

/** What a stream's channel carries: its video, one message each, and now and then the news
 *  that the connection started over. */
export type VideoMessage = ArrayBuffer | string;

/** The channel Rust sends a stream's video through, feeding `decoder`. `active` says
 *  whether anything is still watching (frames of a stream that was stopped are dropped). */
export function videoChannel(decoder: Decoder, active: () => boolean = () => true): Channel<VideoMessage> {
  const channel = new Channel<VideoMessage>();
  channel.onmessage = (message) => {
    if (typeof message === 'string') decoder.reset();
    else if (active()) decoder.push(message);
  };
  return channel;
}
