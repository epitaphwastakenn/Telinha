import { execFileSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const dir = join(homedir(), '.telinha');
const store = join(dir, 'android-release.jks');
const properties = join(dir, 'android-keystore.properties');
if (existsSync(store) || existsSync(properties)) {
  console.log(`Já existe uma chave do Android em ${dir}. Nada foi alterado.`);
  process.exit(0);
}

mkdirSync(dir, { recursive: true });
const password = randomBytes(24).toString('hex');
const keytool = process.env.JAVA_HOME ? join(process.env.JAVA_HOME, 'bin', 'keytool') : 'keytool';
execFileSync(keytool, ['-genkeypair', '-keystore', store, '-storetype', 'PKCS12', '-alias', 'telinha', '-keyalg', 'RSA', '-keysize', '4096', '-validity', '18250', '-dname', 'CN=Telinha', '-storepass', password, '-keypass', password], { stdio: 'inherit' });
writeFileSync(properties, `storeFile=${store.split(/[\\/]/).join('/')}\nstorePassword=${password}\nkeyAlias=telinha\nkeyPassword=${password}\n`, { mode: 0o600 });
console.log(`Chave do Android criada em ${store}. Guarde uma cópia dela e de ${properties}: sem as duas, quem já instalou o app não consegue mais atualizar.`);
