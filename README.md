# Telinha

Telinha é um app de transmissão de tela e chat para grupos fechados de amigos. Cada comunidade roda na conta da Cloudflare de quem a criou: não existe servidor central, e nada do que você faz passa pela conta de outra pessoa.

- **Transmissão de tela** com som, em WebRTC (H.264 + Opus) pelo Cloudflare Realtime. No Android, a tela do celular também vai ao vivo (por enquanto sem o som do aparelho) e continua com o app em segundo plano.
- **Qualidade que se adapta**: a tela vai em duas resoluções, e quem está com a conexão ruim passa sozinho para a menor em vez de travar (dá para fixar a original ou a econômica no menu da transmissão).
- **Câmera** no computador e no celular: sozinha, como uma transmissão, ou numa bolha sobre a tela compartilhada, que cada pessoa move, redimensiona ou recolhe do seu jeito.
- **Grupos** com canais de texto e palcos, cargos, convites e conversas privadas entre amigos.
- **Chat** com respostas, reações, emojis, GIFs do Klipy e imagens (opcionais).
- **Perfis** com foto, banner, bordas animadas, temas e fontes.
- **Windows e Android**, com a mesma interface.
- **Avisos com o app fechado** no Android (opcional): o Telinha fica conectado em segundo plano e avisa das mensagens e de quem entrou ao vivo, sem depender de serviço de notificação de terceiros.

## Baixar

Pegue a versão mais recente em [Releases](https://github.com/epitaphwastakenn/Telinha/releases/latest): `Telinha.exe` para Windows e `Telinha.apk` para Android.

Os dois se atualizam a partir daqui e só aceitam versões assinadas pelo projeto. No Windows a atualização é automática, ao abrir o app. No Android o app avisa que há versão nova, baixa e abre o instalador do sistema para você confirmar (na primeira vez o Android pede permissão para o Telinha instalar apps).

## Entrar numa comunidade

Peça um convite a quem já está em uma. O convite é um link como `https://telinha.exemplo.workers.dev/i/AbCdEf`: abra o Telinha, escolha **Tenho um convite**, cole o link e crie a sua conta. Você não precisa de conta na Cloudflare para isso.

### Já tenho uma conta

Para entrar com uma conta que você já tem, num celular ou computador novo, escolha **Já tenho uma conta**, digite o endereço da comunidade (como `telinha.exemplo.workers.dev`) e entre com seu usuário e senha. Não precisa de convite. O endereço aparece em **Configurações → Minha conta → Comunidade**, no aparelho em que você já entrou, com um botão para copiar.

## Criar a sua comunidade

O app tem um passo a passo com imagens em **Criar minha comunidade**. O mesmo guia está em [docs/criar-comunidade.md](docs/criar-comunidade.md). Em resumo:

1. Crie uma conta gratuita na Cloudflare (não pede cartão).
2. Decida se o chat terá imagens. Elas usam o armazenamento R2, que a Cloudflare só ativa com um cartão cadastrado.
3. Crie um token de API e cole no app. O Telinha instala o servidor sozinho na sua conta.

### O que custa

| | Faixa gratuita da Cloudflare | O que o Telinha faz |
|---|---|---|
| Transmissão (Realtime) | 1.000 GB por mês | Avisa em 800 GB e bloqueia novas transmissões em 900 GB |
| Banco de dados (D1) e servidor (Workers) | Limites diários; ao passar, param em vez de cobrar | Nada a fazer |
| Imagens do chat (R2, opcional) | 10 GB guardados, 1 milhão de gravações e 10 milhões de leituras por mês | Limita a 3 GB e apaga as imagens mais antigas |

Sem cartão cadastrado, a Cloudflare não tem como cobrar você. Com cartão (necessário para o R2), o Telinha segura o uso dentro da faixa gratuita, mas a conta é sua: se o uso passar da faixa por qualquer motivo, a cobrança vai para o seu cartão.

Sem R2, tudo funciona menos o envio de imagens no chat. Fotos de perfil, banners e ícones de grupo continuam funcionando (até 1 MB cada, guardados no banco de dados).

## Como funciona

```
App (Tauri 2 + Svelte 5)  ──HTTPS/WebSocket──▶  Worker da comunidade (Cloudflare Workers)
        │                                         ├─ D1: contas, grupos, mensagens
        │                                         ├─ Durable Objects: salas ao vivo e medição de uso
        └──────── WebRTC ───────────────────────▶ ├─ Realtime: vídeo e áudio
                                                  └─ R2 (opcional): imagens do chat
```

- O app guarda o endereço da comunidade escolhida e fala só com ela. É possível entrar em várias e trocar entre elas.
- O token da Cloudflare do dono fica guardado no aparelho dele e, como segredo, no Worker da comunidade, que o usa para medir o consumo de transmissão.
- O código do Worker vai embutido no app. O dono atualiza o servidor pelo botão em **Configurações → Minha conta → Servidor da comunidade**.

## Desenvolvimento

Requisitos: Rust, Node.js, CMake e as ferramentas de C++ do Visual Studio (o codec de áudio libopus é compilado junto). Com o [NASM](https://nasm.us) no `PATH`, o OpenH264 (o codificador de vídeo reserva, para computadores sem um na placa de vídeo) é compilado com instruções SIMD; sem ele, funciona, mas gasta bem mais processador.

```powershell
cd cloudflare\worker
npm install
npm run db:local
npm run dev -- --var BOOTSTRAP_TOKEN:troque-este-token --var REALTIME_APP_ID:local --var REALTIME_APP_SECRET:local
```

Em outro terminal:

```powershell
cd web
npm install
npm run build
cd ..
$env:SEALSCREEN_API_URL = 'http://127.0.0.1:8787'
cargo run -p telinha-desktop
```

Contas, grupos e chat funcionam localmente. Vídeo e áudio exigem um app real do Cloudflare Realtime, ou o SFU de teste que vem no repositório:

```powershell
cargo run -p sealscreen-engine --example mini_sfu -- 8899
```

e, no comando do servidor acima, acrescente `--var REALTIME_API:http://127.0.0.1:8899/v1`.

Ele imita só o que o Telinha usa do Realtime. `PUT /v1/apps/local/sessions/loss/10` faz o SFU descartar 10% dos pacotes, para ver a qualidade automática agir. O exemplo `stream_probe` transmite e assiste sem abrir o app. O exemplo `hdr_probe` confere as cores e mede o custo da captura em um monitor com HDR (`colors`, `cost`, `live` e `switch`).

- `web/`: a interface (Svelte 5 + TypeScript). `npm run check` e `npm test`.
- `crates/desktop/`: o app Tauri. O `build.rs` empacota o Worker com o esbuild e o embute no executável.
- `crates/cloud/`: cliente da API, escolha de comunidade (`server.rs`), instalador pela API da Cloudflare (`provision.rs`) e atualizador (`update.rs`).
- `crates/engine/`: captura de tela, codecs e WebRTC.
- `cloudflare/worker/`: o servidor de cada comunidade e as migrações do banco. `npm run check` e `npm test` (sobe um Worker local para cada conjunto de testes).
- `scripts/build-android.sh`: gera o APK (`--release` para o assinado).

Variáveis úteis: `SEALSCREEN_API_URL` (força uma comunidade), `TELINHA_NO_UPDATE=1` (não se atualiza), `TELINHA_RELEASES_URL` (busca atualizações em outro endereço, ao rodar ou já na compilação; a assinatura continua sendo exigida), `TELINHA_TEST_SESSION=<arquivo>` (guarda a sessão num arquivo em vez do cofre do sistema).

## Publicar versões

As atualizações saem dos Releases deste repositório. Cada versão leva um `latest.json` (Windows) e um `latest-android.json` (Android) assinados com Ed25519, e o app recusa qualquer versão cuja assinatura não confira com a chave pública embutida em `crates/cloud/src/update.rs`.

Num fork, troque o endereço em `releases()` e a chave em `public_key()` (gere a sua com `node scripts/new-release-key.mjs`). Para o Android, gere também a chave que assina o APK com `node scripts/new-android-key.mjs`: o Android só atualiza um app por outro assinado com a mesma chave. Depois:

1. Aumente `version` em `Cargo.toml` e escreva a seção da versão em `CHANGELOG.md`.
2. Rode `.\scripts\publish-release.ps1`.

O script compila o Windows e o Android, assina e cria o Release com `Telinha.exe`, `Telinha.apk` e os dois manifestos (`-NoAndroid` publica só o Windows). Antes de publicar ele instala o APK num emulador Android ligado e confere que o app abre e continua aberto; sem emulador ligado, para (`-SkipSmoke` pula esse teste). O CI faz o mesmo a cada mudança. As chaves ficam em `~/.telinha/`, fora do repositório: guarde cópias delas.

## Licença

[GPLv3](LICENSE). Você pode usar, estudar, modificar e redistribuir o Telinha, desde que as versões redistribuídas continuem abertas sob a mesma licença.

Créditos: ícones do [Lucide](https://lucide.dev) (ISC), dados de emoji do [emojibase](https://emojibase.dev) (MIT) e GIFs pelo [Klipy](https://klipy.com).
