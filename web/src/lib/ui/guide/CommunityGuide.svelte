<script lang="ts">
  import { app } from '../../state.svelte';
  import { goStage, inspectToken, setup, stageProgress, steps } from '../../community.svelte';
  import * as icons from '../../icons';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Btn from '../Btn.svelte';
  import Icon from '../Icon.svelte';
  import LoadingDots from '../LoadingDots.svelte';
  import Switch from '../Switch.svelte';
  import TextField from '../TextField.svelte';
  import Guide from './Guide.svelte';

  let { onsubmit }: { onsubmit: () => void } = $props();

  const p = $derived(app.palette);
  const stepAt = $derived(steps.findIndex(([id]) => id === setup.step));
  const progress = $derived(stageProgress());
  const box = $derived(`border-radius:${rad(10)}px;background:${withAlpha(p.base, 0.45)};border:1px solid ${rgba(p.glass_border)}`);
  let klipyHelp = $state(false);

  const intro: [string, string, string][] = [
    [icons.CLOUD, 'Uma conta gratuita na Cloudflare', 'Você cria em dois minutos. Não pede cartão nem domínio.'],
    [icons.PHOTO, 'Imagens no chat são opcionais', 'Elas usam um armazenamento que pede cartão. Você decide no passo 2, com tudo explicado.'],
    [icons.KEY, 'Um token liga tudo', 'Você cria o token na Cloudflare, cola aqui e o Telinha instala o servidor sozinho.'],
  ];
  const plain: [boolean, string][] = [
    [true, 'Transmissão de tela com som'],
    [true, 'Chat de texto, links, respostas e reações'],
    [true, 'GIFs do Klipy, com uma chave gratuita'],
    [true, 'Foto de perfil, banner e ícone de grupo, até 1 MB cada'],
    [false, 'Enviar imagens e prints no chat'],
  ];
  const full: [boolean, string][] = [
    [true, 'Tudo da opção sem imagens'],
    [true, 'Enviar imagens e prints no chat, até 3 MB cada'],
  ];

  function wantStorage() {
    setup.images = true;
    goStage('storage');
  }
</script>

{#snippet choice(on: boolean, title: string, tag: string, tagColor: number, rows: [boolean, string][], pick: () => void)}
  <div
    class="choice pointer"
    role="button"
    tabindex="-1"
    onclick={pick}
    onkeydown={() => {}}
    style="border-radius:{rad(12)}px;background:{withAlpha(on ? p.accent : p.base, on ? 0.1 : 0.45)};border:1px solid {on ? withAlpha(p.accent, 0.6) : rgba(p.glass_border)}"
  >
    <div class="choice-head">
      <div class="radio" style="border:2px solid {rgb(on ? p.accent : p.muted)}">
        {#if on}<div style="width:8px;height:8px;border-radius:999px;background:{rgb(p.accent)}"></div>{/if}
      </div>
      <div style="flex:1 1 0%;min-width:0;font-size:{ts(FONT + 1)}px;font-weight:600;color:{rgb(p.text)}">{title}</div>
      <div class="tag" style="border-radius:{rad(999)}px;background:{withAlpha(tagColor, 0.14)};border:1px solid {withAlpha(tagColor, 0.4)};color:{rgb(tagColor)};font-size:{ts(FONT_SM - 1)}px">{tag}</div>
    </div>
    {#each rows as [ok, text] (text)}
      <div class="row" style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(ok ? p.text : p.muted)}">
        <div class="tick" style="color:{rgb(ok ? p.green : p.danger)}"><Icon glyph={ok ? icons.CHECK : icons.CLOSE} size={11} /></div>
        {text}
      </div>
    {/each}
  </div>
{/snippet}

{#if setup.working}
  <div class="list">
    {#each steps as [id, label], i (id)}
      <div class="line" style="font-size:{ts(FONT)}px;color:{rgb(i <= stepAt ? p.text : p.muted)}">
        <div class="mark" style="color:{rgb(i < stepAt ? p.green : p.accent)}">
          {#if i < stepAt}<Icon glyph={icons.SUCCESS} size={13} />{:else if i === stepAt}<LoadingDots color={p.accent} />{/if}
        </div>
        {label}
      </div>
    {/each}
  </div>
{:else}
  {#if setup.stage !== 'intro'}
    <div class="progress">
      {#each { length: progress[1] } as _, i (i)}
        <div style="flex:1 1 0%;height:3px;border-radius:999px;background:{i < progress[0] ? rgb(p.accent) : rgba(p.glass_border)}"></div>
      {/each}
    </div>
  {/if}

  {#if setup.stage === 'intro'}
    <div class="list">
      {#each intro as [glyph, title, text], i (i)}
        <div class="point" style={box}>
          <div class="badge" style="border-radius:{rad(9)}px;background:{withAlpha(p.accent, 0.14)};color:{rgb(p.accent)}"><Icon {glyph} size={15} /></div>
          <div style="flex:1 1 0%;min-width:0">
            <div style="font-size:{ts(FONT)}px;font-weight:600;color:{rgb(p.text)}">{i + 1}. {title}</div>
            <div style="font-size:{ts(FONT_SM + 0.5)}px;line-height:1.4;color:{rgb(p.muted)}">{text}</div>
          </div>
        </div>
      {/each}
    </div>
    <div class="text" style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
      Só você passa por isso. Seus amigos entram pelo link de convite, sem conta na Cloudflare. A Cloudflare dá de graça até 1.000 GB de transmissão por mês; o Telinha avisa em 800 GB e bloqueia novas transmissões em 900 GB, para a comunidade nunca passar da faixa gratuita.
    </div>
  {:else if setup.stage === 'account'}
    <Guide topic="account" />
  {:else if setup.stage === 'images'}
    {@render choice(!setup.images, 'Sem imagens no chat', 'Sem cartão', p.green, plain, () => (setup.images = false))}
    {@render choice(setup.images, 'Com imagens no chat', 'Pede cartão', 0xf5b942, full, () => (setup.images = true))}
    <div class="text" style="{box};padding:10px 12px;font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
      <span style="font-weight:600;color:{rgb(p.text)}">Como fica o custo com imagens.</span>
      Elas vão para o R2, o armazenamento da Cloudflare. Ele é gratuito até 10 GB guardados, 1 milhão de gravações e 10 milhões de leituras por mês, mas a Cloudflare só ativa o R2 em contas com cartão cadastrado.
      <br /><br />
      O Telinha limita as imagens do chat a 3 GB e apaga as mais antigas quando passa disso, então uma comunidade de amigos fica bem abaixo da faixa gratuita. Mesmo assim a conta é sua: se o uso passar da faixa gratuita por qualquer motivo, a Cloudflare cobra no seu cartão, e o Telinha não tem como impedir isso por completo.
      <br /><br />
      Com um cartão na conta, a transmissão acima de 1.000 GB por mês também passa a poder ser cobrada. O bloqueio do Telinha em 900 GB existe para isso não acontecer.
      <br /><br />
      <span style="font-weight:600;color:{rgb(p.text)}">Sem cartão cadastrado, a Cloudflare não tem como cobrar você.</span>
    </div>
  {:else if setup.stage === 'storage'}
    <Guide topic="storage" />
  {:else if setup.stage === 'token'}
    <Guide topic="token" />
    <TextField id="auth-token" label="TOKEN DA CLOUDFLARE" placeholder="Cole o token aqui" glyph={icons.KEY} secret={true} bind:value={setup.token} onenter={onsubmit} />
    <div class="text" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      O token fica guardado só neste aparelho e no servidor da sua comunidade, que o usa para medir o consumo. Quem tem o token controla a comunidade: não mande para ninguém.
    </div>
  {:else if setup.account}
    {@const account = setup.account}
    <div class="text" style="{box};padding:10px 12px;font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
      Conta da Cloudflare: <span style="color:{rgb(p.text)}">{account.name}</span>
      {#if account.subdomain}<br />Endereço: <span style="color:{rgb(p.text)}">telinha.{account.subdomain}.workers.dev</span>{/if}
      {#if account.deployed}<br />Essa conta já tem uma comunidade do Telinha: ela será atualizada, sem perder nada.{/if}
    </div>
    {#if !account.subdomain}
      <TextField id="auth-subdomain" label="NOME DO ENDEREÇO" placeholder="minha-turma" glyph={icons.LINK} secret={false} bind:value={setup.subdomain} onenter={onsubmit} />
      <div class="text" style="margin-top:-8px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
        A comunidade ficará em telinha.{setup.subdomain.trim().toLowerCase() || 'minha-turma'}.workers.dev. Esse nome vale para a conta inteira da Cloudflare e é difícil de trocar depois.
      </div>
    {/if}
    <div class="option pointer" role="button" tabindex="-1" onclick={() => (setup.storage = account.storage_enabled && !setup.storage)} onkeydown={() => {}} style={box}>
      <div style="flex:1 1 0%;min-width:0">
        <div style="font-size:{ts(FONT)}px;font-weight:600">Imagens no chat</div>
        <div class="text" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
          {#if account.storage_enabled}
            Usa o R2 dessa conta. Desligado, o chat fica sem imagens.
          {:else}
            O R2 não está ativado nessa conta, então o chat fica sem imagens. Dá para ligar depois, pelas configurações.
          {/if}
        </div>
      </div>
      <Switch on={setup.storage} />
    </div>
    {#if !account.storage_enabled && setup.images}
      <div class="pair">
        <Btn tone="secondary" glyph={icons.INFO} text="Ver como ativar o R2" onclick={wantStorage} style="height:34px;flex:1 1 0%" />
        <Btn tone="secondary" glyph={icons.REFRESH} text="Verificar de novo" onclick={() => void inspectToken()} style="height:34px;flex:1 1 0%" />
      </div>
    {/if}
    <TextField id="auth-klipy" label="CHAVE DO KLIPY (OPCIONAL)" placeholder="Para ter GIFs no chat" glyph={icons.KEY} secret={true} bind:value={setup.klipy} onenter={onsubmit} />
    <Btn tone="ghost" glyph={icons.INFO} text={klipyHelp ? 'Esconder o passo a passo do Klipy' : 'Como conseguir a chave do Klipy'} onclick={() => (klipyHelp = !klipyHelp)} style="height:30px;margin-top:-8px;align-self:flex-start" />
    {#if klipyHelp}
      <div class="text" style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
        O Klipy é o serviço que fornece os GIFs. A chave é gratuita. Sem ela a comunidade funciona normalmente, só sem o botão de GIF; dá para colocar depois, nas configurações.
      </div>
      <Guide topic="klipy" />
    {/if}
  {/if}
{/if}

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .mark {
    width: 26px;
    height: 16px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .progress {
    display: flex;
    gap: 4px;
  }
  .point {
    padding: 10px 12px;
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .badge {
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .text {
    line-height: 1.45;
  }
  .choice {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .choice-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 2px;
  }
  .radio {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    border-radius: 999px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .tag {
    flex-shrink: 0;
    padding: 2px 8px;
    font-weight: 700;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 26px;
  }
  .tick {
    width: 14px;
    flex-shrink: 0;
    display: flex;
    justify-content: center;
  }
  .option {
    padding: 10px 12px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .pair {
    display: flex;
    gap: 8px;
    margin-top: -8px;
  }
</style>
