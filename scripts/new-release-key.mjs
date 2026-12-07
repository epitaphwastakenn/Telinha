import { createPrivateKey, createPublicKey, generateKeyPairSync } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';

const keyPath = process.env.TELINHA_RELEASE_KEY || join(homedir(), '.telinha', 'release-key.pem');
if (!existsSync(keyPath)) {
  mkdirSync(dirname(keyPath), { recursive: true });
  writeFileSync(keyPath, generateKeyPairSync('ed25519').privateKey.export({ type: 'pkcs8', format: 'pem' }), { mode: 0o600 });
  console.log(`Chave criada em ${keyPath}. Guarde uma cópia: sem ela não dá para publicar atualizações.`);
}

const publicKey = createPublicKey(createPrivateKey(readFileSync(keyPath))).export({ type: 'spki', format: 'der' }).subarray(-32).toString('hex');
console.log(`Chave pública (vai em public_key, crates/cloud/src/update.rs): ${publicKey}`);
