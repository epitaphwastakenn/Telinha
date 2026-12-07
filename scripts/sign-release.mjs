import { createHash, createPrivateKey, sign } from 'node:crypto';
import { readFileSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [file, version, output, platform = 'windows'] = process.argv.slice(2);
if (!file || !version || !output) {
  console.error('uso: node scripts/sign-release.mjs <arquivo> <versão> <manifesto.json> [windows|android]');
  process.exit(1);
}

const keyPath = process.env.TELINHA_RELEASE_KEY || join(homedir(), '.telinha', 'release-key.pem');
const key = createPrivateKey(readFileSync(keyPath));
const sha256 = createHash('sha256').update(readFileSync(file)).digest('hex');
const size = statSync(file).size;
const label = platform === 'android' ? 'telinha-release-android' : 'telinha-release';
const signature = sign(null, Buffer.from(`${label}\n${version}\n${sha256}\n${size}`), key).toString('hex');
const manifest = { version, sha256, size, notes: process.env.TELINHA_NOTES || '', signature };

writeFileSync(output, JSON.stringify(manifest));
console.log(JSON.stringify(manifest));
