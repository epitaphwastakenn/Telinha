const emojiPngCache = new Map<string, Promise<number[] | null>>();
export const sentEmojiSprites = new Set<string>();

export async function rasterizeEmojiPng(emoji: string): Promise<number[] | null> {
  let cached = emojiPngCache.get(emoji);
  if (!cached) {
    cached = (async () => {
      try {
        const size = 56;
        const canvas = new OffscreenCanvas(size, size);
        const ctx = canvas.getContext('2d');
        if (!ctx) return null;
        ctx.clearRect(0, 0, size, size);
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.shadowColor = 'rgba(0, 0, 0, 0.48)';
        ctx.shadowBlur = 5;
        ctx.shadowOffsetY = 2;
        ctx.font = '38px "Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", sans-serif';
        ctx.fillText(emoji, size / 2, size / 2 + 2);
        const blob = await canvas.convertToBlob({ type: 'image/png' });
        return Array.from(new Uint8Array(await blob.arrayBuffer()));
      } catch {
        return null;
      }
    })();
    emojiPngCache.set(emoji, cached);
  }
  return cached;
}
