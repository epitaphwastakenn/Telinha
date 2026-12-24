import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import { build } from "esbuild";

const bundle = await build({ entryPoints: ["src/gifs.ts"], bundle: true, write: false, format: "esm" });
const { searchGifs, signedGif, verifiedGif } = await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString("base64")}`);

const media = (name, width, height) => ({ url: `https://static.klipy.com/${name}`, width, height });
const items = [
  { id: 1, title: "gato", file: { md: { gif: media("md.gif", 640, 488), webp: media("md.webp", 640, 488) }, sm: { gif: media("sm.gif", 220, 168), webp: media("sm.webp", 220, 168) } } },
  { type: "ad", file: { md: { gif: media("ad.gif", 10, 10) } } },
  { id: 2, title: "só gif", file: { md: { gif: media("md2.gif", 300, 200) }, xs: { gif: media("xs2.gif", 90, 60), webp: { url: "http://static.klipy.com/xs2.webp", width: 90, height: 60 } } } },
  { id: 3, title: "só webp", file: { sm: { webp: media("sm3.webp", 220, 168) } } },
];
globalThis.fetch = async () => Response.json({ data: { data: items, has_next: true } });

const search = async (secret) => (await searchGifs({ url: new URL("https://x/v1/gifs"), env: { KLIPY_API_KEY: secret }, user: { id: "ana" } })).json();
const mac = (secret, gif) => createHmac("sha256", secret).update(`${gif.url}|${gif.width}|${gif.height}`).digest("hex").slice(0, 32);

for (const secret of ["um", "um", "dois"]) {
  const { gifs, has_next } = await search(secret);
  assert.equal(has_next, true);
  assert.deepEqual(gifs.map(gif => gif.id), ["1", "2"]);
  const [cat, plain] = gifs;
  assert.equal(cat.url, "https://static.klipy.com/md.gif");
  assert.deepEqual([cat.preview, cat.preview_width, cat.preview_height], ["https://static.klipy.com/sm.webp", 220, 168]);
  assert.equal(plain.preview, "https://static.klipy.com/xs2.gif");
  for (const gif of gifs) {
    assert.equal(gif.sig, mac(secret, gif));
    const stored = await verifiedGif({ KLIPY_API_KEY: secret }, gif);
    assert.deepEqual(stored, { url: gif.url, width: gif.width, height: gif.height, title: gif.title });
    assert.deepEqual(await signedGif({ KLIPY_API_KEY: secret }, stored), { ...stored, sig: gif.sig });
    assert.equal(await verifiedGif({ KLIPY_API_KEY: `${secret}x` }, gif), null);
  }
}
console.log("GIF search: light previews, plain GIFs to send and signatures per key passed.");
