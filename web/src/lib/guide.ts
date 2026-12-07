export type Topic = 'account' | 'storage' | 'token' | 'klipy';

export interface GuideStep {
  text: string;
  shot?: string;
  items?: string[];
  link?: [string, string];
}

export const guides: Record<Topic, GuideStep[]> = {
  account: [
    { text: 'Abra a página de cadastro da Cloudflare. Entre com Google, Apple ou GitHub, ou informe **e-mail** e **senha**, marque **Verify you are human** e clique em **Sign up**.', link: ['Abrir o cadastro da Cloudflare', 'https://dash.cloudflare.com/sign-up'], shot: 'conta-1' },
    { text: 'Se você se cadastrou por e-mail, a Cloudflare manda uma mensagem de confirmação. Abra-a e clique no link para **verificar o e-mail**: sem isso ela não deixa criar o servidor.' },
    { text: 'Se ela perguntar o que você quer fazer ou pedir um domínio, pode pular. O Telinha não usa domínio nem plano pago.' },
  ],
  storage: [
    { text: 'No painel da Cloudflare, abra **Storage & databases** e depois **R2** no menu da esquerda.', link: ['Abrir o R2 no painel', 'https://dash.cloudflare.com/?to=/:account/r2/overview'] },
    { text: 'A página mostra a faixa gratuita e o botão **Add R2 subscription to my account**. Clique nele; se a conta ainda não tiver um cartão, a Cloudflare pede um agora. O total na hora é **$0.00**: só há cobrança se o uso passar da faixa gratuita.', shot: 'r2-1' },
    { text: 'Pronto. Não precisa criar nada lá dentro: o Telinha cria o espaço das imagens sozinho.' },
  ],
  token: [
    { text: 'Abra a página de tokens e clique em **Create token**.', link: ['Abrir a página de tokens', 'https://dash.cloudflare.com/profile/api-tokens'], shot: 'token-1' },
    { text: 'Em **Token name**, escreva **Telinha**. Em **Policies**, clique na primeira linha, **Start from scratch**.', shot: 'token-2' },
    {
      text: 'Deixe **Include** e **All accounts** como estão. Use a busca **Search for permission groups** para achar cada uma destas seis permissões e marque o nível indicado:',
      items: ['Workers Scripts · Edit', 'D1 · Edit', 'Workers R2 Storage · Edit', 'Cloudflare Realtime · Edit', 'Account Analytics · Read', 'Account Settings · Read'],
    },
    { text: 'Para conferir, os contadores das categorias ficam assim: **Developer Platform 3**, **Analytics & Logs 1**, **Media 1** e **Account & Billing 1**.', shot: 'token-3' },
    { text: 'Deixe **Token expiration** em **No expiration** e clique em **Continue to summary**. Confira se as seis permissões aparecem e clique em **Create Token**.', shot: 'token-4' },
    { text: 'Copie o token pelo botão ao lado dele e cole no campo abaixo. A Cloudflare só mostra ele **uma vez**.', shot: 'token-5' },
  ],
  klipy: [
    { text: 'Abra o painel de parceiros do Klipy, crie uma conta e entre em **API Keys** no menu da esquerda.', link: ['Abrir o painel do Klipy', 'https://partner.klipy.com/api-keys'] },
    { text: 'Clique em **Add Platform**, dê um nome (por exemplo, telinha) e depois clique em **Create Key**.', shot: 'klipy-2' },
    { text: 'A chave aparece em **Your Key**. Copie pelo ícone ao lado dela e cole no campo da chave do Klipy.' },
    { text: 'Ela nasce com o status **TESTING**, que permite 100 buscas por hora. Se a comunidade crescer e o limite apertar, peça no mesmo painel o acesso de produção, que não tem limite.' },
  ],
};

export function rich(text: string): { text: string; strong: boolean }[] {
  return text.split('**').map((part, i) => ({ text: part, strong: i % 2 === 1 })).filter((part) => part.text);
}
