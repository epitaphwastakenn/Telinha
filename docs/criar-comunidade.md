# Criar a sua comunidade

Este é o mesmo passo a passo que o app mostra em **Criar minha comunidade**. Só quem cria a comunidade passa por ele: os amigos entram pelo link de convite, sem conta na Cloudflare.

A comunidade roda na sua própria conta da Cloudflare, de graça dentro dos limites dela. A Cloudflare dá até 1.000 GB de transmissão por mês; o Telinha avisa em 800 GB e bloqueia novas transmissões em 900 GB, para a comunidade não passar da faixa gratuita.

## 1. Crie uma conta na Cloudflare

1. Abra o [cadastro da Cloudflare](https://dash.cloudflare.com/sign-up). Entre com Google, Apple ou GitHub, ou informe e-mail e senha, marque **Verify you are human** e clique em **Sign up**.

   ![Cadastro da Cloudflare](../web/public/onboarding/conta-1.webp)

2. Se você se cadastrou por e-mail, abra a mensagem de confirmação e clique no link para verificar o e-mail. Sem isso a Cloudflare não deixa criar o servidor.
3. Se ela perguntar o que você quer fazer ou pedir um domínio, pode pular. O Telinha não usa domínio nem plano pago.

A conta é gratuita e não pede cartão.

## 2. Decida se o chat terá imagens

| | Sem imagens no chat | Com imagens no chat |
|---|---|---|
| Cartão na Cloudflare | Não precisa | Precisa |
| Transmissão de tela com som | Sim | Sim |
| Chat de texto, links, respostas e reações | Sim | Sim |
| GIFs do Klipy (com uma chave gratuita) | Sim | Sim |
| Foto de perfil, banner e ícone de grupo | Sim, até 1 MB cada | Sim |
| Enviar imagens e prints no chat | Não | Sim, até 3 MB cada |

**Como fica o custo com imagens.** Elas vão para o R2, o armazenamento da Cloudflare. Ele é gratuito até 10 GB guardados, 1 milhão de gravações e 10 milhões de leituras por mês, mas a Cloudflare só ativa o R2 em contas com cartão cadastrado.

O Telinha limita as imagens do chat a 3 GB e apaga as mais antigas quando passa disso, então uma comunidade de amigos fica bem abaixo da faixa gratuita. Mesmo assim a conta é sua: se o uso passar da faixa gratuita por qualquer motivo, a Cloudflare cobra no seu cartão, e o Telinha não tem como impedir isso por completo.

Com um cartão na conta, a transmissão acima de 1.000 GB por mês também passa a poder ser cobrada. O bloqueio do Telinha em 900 GB existe para isso não acontecer.

**Sem cartão cadastrado, a Cloudflare não tem como cobrar você.** Dá para começar sem imagens e ligar depois, em **Configurações → Minha conta → Servidor da comunidade**.

### Ativar o R2 (só para quem quer imagens)

1. No painel da Cloudflare, abra **Storage & databases** e depois **R2**.
2. A página mostra a faixa gratuita e o botão **Add R2 subscription to my account**. Clique nele; se a conta ainda não tiver um cartão, a Cloudflare pede um agora. O total na hora é $0.00.

   ![Página do R2](../web/public/onboarding/r2-1.webp)

3. Pronto. Não precisa criar nada lá dentro: o Telinha cria o espaço das imagens sozinho.

## 3. Crie o token

O token é a chave que deixa o Telinha montar a comunidade na sua conta.

1. Abra a [página de tokens](https://dash.cloudflare.com/profile/api-tokens) e clique em **Create token**.

   ![Página de tokens](../web/public/onboarding/token-1.webp)

2. Em **Token name**, escreva **Telinha**. Em **Policies**, clique na primeira linha, **Start from scratch**.

   ![Criar token](../web/public/onboarding/token-2.webp)

3. Deixe **Include** e **All accounts** como estão. Use a busca **Search for permission groups** para achar cada uma destas seis permissões e marque o nível indicado:

   - Workers Scripts · Edit
   - D1 · Edit
   - Workers R2 Storage · Edit
   - Cloudflare Realtime · Edit
   - Account Analytics · Read
   - Account Settings · Read

4. Para conferir, os contadores das categorias ficam assim: **Developer Platform 3**, **Analytics & Logs 1**, **Media 1** e **Account & Billing 1**.

   ![Permissões marcadas](../web/public/onboarding/token-3.webp)

5. Deixe **Token expiration** em **No expiration** e clique em **Continue to summary**. Confira se as seis permissões aparecem e clique em **Create Token**.

   ![Resumo do token](../web/public/onboarding/token-4.webp)

6. Copie o token pelo botão ao lado dele e cole no Telinha. A Cloudflare só mostra ele uma vez.

   ![Token criado](../web/public/onboarding/token-5.webp)

O token fica guardado só no seu aparelho e no servidor da sua comunidade, que o usa para medir o consumo. Quem tem o token controla a comunidade: não mande para ninguém.

## 4. Confira e crie

O Telinha mostra a conta encontrada e pede um nome para o endereço (por exemplo, `minha-turma`, que vira `telinha.minha-turma.workers.dev`). Esse nome vale para a conta inteira da Cloudflare. Clique em **Criar comunidade** e espere um ou dois minutos; um endereço novo pode demorar um pouco mais para entrar no ar.

Depois crie a sua conta de dono, crie um grupo e mande o link de convite para os amigos.

## GIFs do Klipy (opcional)

O Klipy fornece os GIFs. A chave é gratuita; sem ela a comunidade funciona normalmente, só sem o botão de GIF.

1. Abra o [painel de parceiros do Klipy](https://partner.klipy.com/api-keys), crie uma conta e entre em **API Keys**.
2. Clique em **Add Platform**, dê um nome e depois clique em **Create Key**.

   ![Painel do Klipy](../web/public/onboarding/klipy-2.webp)

3. A chave aparece em **Your Key**. Copie e cole no campo da chave do Klipy, na criação da comunidade ou depois, nas configurações.
4. Ela nasce com o status **TESTING**, que permite 100 buscas por hora. Se o limite apertar, peça no mesmo painel o acesso de produção.

## Atualizar o servidor

Quando sair uma versão nova do Telinha com mudanças no servidor, o dono vê o botão **Atualizar** em **Configurações → Minha conta → Servidor da comunidade**. A atualização mantém contas, grupos, mensagens e imagens.
