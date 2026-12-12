<!-- Configurações → Minha conta: the profile card, the month's traffic, security, news and
     sign out (`account_page`). -->
<script lang="ts">
  import { bannerUrl } from '../../api';
  import { app } from '../../state.svelte';
  import { serverHost } from '../../server';
  import { admin, loadAdmin, steps, updateCommunity } from '../../community.svelte';
  import { onMount } from 'svelte';
  import TextField from '../TextField.svelte';
  import LoadingDots from '../LoadingDots.svelte';
  import Guide from '../guide/Guide.svelte';
    import { hooks, settingsUi } from '../../settings.svelte';
  import { nameStyle } from '../../fonts';
  import * as icons from '../../icons';
  import { contentSolid, FONT, FONT_SM, mix, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Avatar from '../Avatar.svelte';
  import Btn from '../Btn.svelte';
  import AccountBanner from './AccountBanner.svelte';
  import AccountBannerLive from './AccountBannerLive.svelte';
  import Section from '../Section.svelte';
  import ShellBlock from '../ShellBlock.svelte';
  import ShellRule from '../ShellRule.svelte';
  import RowText from './RowText.svelte';

  const p = $derived(app.palette);
  const user = $derived(app.account.user!);
  const usage = $derived(app.account.usage);
  const used = $derived(usage ? usage.reserved_bytes / 1_000_000_000 : 0);
  const surface = $derived(mix(contentSolid(p), p.elevated, 0.45));
  const banner = $derived(user.banner_version > 0 ? bannerUrl(user.id, user.banner_version) : null);
  let help = $state<'storage' | 'klipy' | null>(null);
  let copied = $state(false);
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;
  const adminStep = $derived(steps.find(([id]) => id === admin.step)?.[1] ?? 'Aplicando');

  onMount(() => {
    void loadAdmin();
    void app.account.loadUsage();
    return () => clearTimeout(copiedTimer);
  });

  async function copyAddress() {
    if (!app.info.server) return;
    try {
      await navigator.clipboard.writeText(serverHost(app.info.server));
    } catch {
      return;
    }
    copied = true;
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied = false), 1600);
  }
</script>

{#snippet fact(label: string, value: string)}
  <div style="flex:1 1 0%;min-width:0">
    <Section {label} />
    <div class="truncate" style="margin-top:3px;font-size:{ts(FONT + 0.5)}px">{value}</div>
  </div>
{/snippet}

{#snippet action(title: string, description: string, button: import('svelte').Snippet)}
  <div style="display:flex;align-items:center;gap:12px">
    <RowText {title} {description} />
    {@render button()}
  </div>
{/snippet}

<div style="display:flex;flex-direction:column;gap:24px">
  <div
    style="flex-shrink:0;border-radius:{rad(14)}px;background:{rgb(surface)};border:1px solid {rgba(p.glass_border)}"
  >
    {#if banner == null && user.banner_color == null && user.profile_theme}
      <AccountBannerLive image={banner} color={user.banner_color} theme={user.profile_theme} />
    {:else}
      <AccountBanner image={banner} color={user.banner_color} theme={user.profile_theme} t={0} />
    {/if}
    <div style="padding:0 16px;display:flex;align-items:flex-end;gap:12px">
      <div style="position:relative;margin-top:-38px;padding:5px;border-radius:9999px;background:{rgb(surface)}">
        <Avatar user={user.id} version={user.avatar_version} size={76} />
      </div>
      <div style="flex:1 1 0%;min-width:0;padding-bottom:6px">
        <div
          class="truncate"
          style="{nameStyle(user.name_font, 19)}font-weight:600;color:{rgb(app.account.nameColorFor(user.id, surface, p.text))}"
        >
          {user.display_name}
        </div>
        <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">@{user.username}</div>
      </div>
      <div style="padding-bottom:8px">
        <Btn tone="primary" glyph={icons.EDIT} text="Editar perfil" style="height:34px" onclick={() => hooks.openProfile()} />
      </div>
    </div>
    <div
      style="margin:16px;padding:16px;border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.4)};display:flex;gap:16px"
    >
      {@render fact('Nome de exibição', user.display_name)}
      {@render fact('Usuário de login', `@${user.username}`)}
      {@render fact('Grupos', String(app.account.groups.length))}
    </div>
  </div>
  <ShellBlock
    title="Tráfego do Telinha neste mês"
    description="Limite gratuito da Cloudflare, compartilhado por todas as transmissões desta comunidade."
  >
    <div style="height:8px;border-radius:9999px;background:{rgba(p.glass_border)}">
      <div
        style="height:100%;width:{Math.min(Math.max(used / 1000, 0.005), 1) * 100}%;border-radius:9999px;background:{rgb(used >= 800 ? p.danger : p.accent)}"
      ></div>
    </div>
    <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      {used.toFixed(1)} GB de 1000 GB{usage ? ` · ${usage.month}` : ''}
    </div>
    <!-- Pictures live in storage, not in the streams' traffic: shown here so everything the app
         spends is in one place. -->
    {#if usage && app.info.features.images}
      <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
        Imagens do chat: {usage.images_count} guardadas · {(usage.images_bytes / 1_000_000).toFixed(1)} MB de {(usage.images_cap > 0 ? usage.images_cap / 1e9 : 3).toFixed(0)} GB (passando disso, as mais antigas são apagadas; não gastam o tráfego das transmissões)
      </div>
    {/if}
  </ShellBlock>
  <ShellRule />
  {#snippet security()}
    <Btn tone="secondary" glyph={icons.KEY} text="Abrir" onclick={() => hooks.openProfileSecurity()} />
  {/snippet}
  {@render action('Senha e recuperação', 'Gere um código para recuperar a conta se esquecer a senha.', security)}
  {#snippet changelog()}
    <Btn
      tone="secondary"
      glyph={icons.STAR}
      text="Ver novidades"
      onclick={() => {
        settingsUi.close();
        hooks.openChangelog();
      }}
    />
  {/snippet}
  {@render action('Novidades', 'Veja o que mudou nas últimas versões do Telinha.', changelog)}
  {#snippet community()}
    {#if app.info.server}
      <Btn tone="ghost" glyph={copied ? icons.CHECK : icons.COPY} text={copied ? 'Copiado' : 'Copiar endereço'} onclick={() => void copyAddress()} />
    {/if}
    <Btn tone="secondary" glyph={icons.PEOPLE} text="Trocar" onclick={() => void hooks.switchCommunity()} />
  {/snippet}
  {@render action('Comunidade', app.info.server ? `Você está em ${serverHost(app.info.server)}. Para entrar com esta conta em outro aparelho, escolha Já tenho uma conta e use este endereço.` : 'Entre em outra comunidade com um convite.', community)}
  {#if admin.known}
    <ShellRule />
    <Section label="Servidor da comunidade" />
    {#if admin.working}
      <div style="display:flex;align-items:center;gap:10px;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">
        <LoadingDots color={p.accent} />
        {adminStep}…
      </div>
    {:else}
      {#snippet server()}
        <Btn tone={admin.outdated ? 'primary' : 'secondary'} glyph={icons.REFRESH} text={admin.outdated ? 'Atualizar' : 'Reinstalar'} onclick={() => void updateCommunity()} />
      {/snippet}
      {@render action('Versão do servidor', admin.outdated ? 'Há uma versão nova do servidor para esta comunidade.' : 'O servidor está na versão deste app.', server)}
      {#snippet storage()}
        {#if !admin.features.images}
          <Btn tone="ghost" glyph={icons.INFO} text={help === 'storage' ? 'Esconder' : 'Como ativar'} onclick={() => (help = help === 'storage' ? null : 'storage')} />
        {/if}
        <Btn tone="secondary" text={admin.features.images ? 'Desativar' : 'Ativar'} onclick={() => void updateCommunity({ storage: !admin.features.images })} />
      {/snippet}
      {@render action('Imagens no chat', admin.features.images ? 'Ligadas, guardadas no R2 da sua conta da Cloudflare. Desativar não apaga as imagens já enviadas.' : 'Desligadas. Para ligar, ative antes o R2 na Cloudflare (ele pede um cartão) e depois clique em Ativar.', storage)}
      {#if help === 'storage' && !admin.features.images}
        <div style="font-size:{ts(FONT_SM + 0.5)}px;line-height:1.45;color:{rgb(p.muted)}">
          O R2 é gratuito até 10 GB guardados, 1 milhão de gravações e 10 milhões de leituras por mês, e o Telinha limita as imagens do chat a 3 GB, apagando as mais antigas. Mesmo assim a conta é sua: se o uso passar da faixa gratuita, a Cloudflare cobra no seu cartão. Com cartão na conta, a transmissão acima de 1.000 GB por mês também pode ser cobrada; o Telinha bloqueia novas transmissões em 900 GB.
        </div>
        <Guide topic="storage" />
      {/if}
      <div style="display:flex;align-items:flex-end;gap:12px">
        <TextField label={admin.features.gifs ? 'GIFS (KLIPY) · LIGADOS' : 'GIFS (KLIPY) · DESLIGADOS'} placeholder="Cole uma chave do Klipy para ligar ou trocar" glyph={icons.KEY} secret={true} bind:value={admin.klipy} style="flex:1 1 0%;min-width:0" />
        <Btn tone="secondary" text="Salvar" onclick={() => admin.klipy.trim() && void updateCommunity({ klipyKey: admin.klipy.trim() })} style="height:38px" />
        {#if admin.features.gifs}
          <Btn tone="secondary" text="Desligar" onclick={() => void updateCommunity({ klipyKey: '' })} style="height:38px" />
        {/if}
      </div>
      {#if !admin.features.gifs}
        <Btn tone="ghost" glyph={icons.INFO} text={help === 'klipy' ? 'Esconder o passo a passo do Klipy' : 'Como conseguir a chave do Klipy'} onclick={() => (help = help === 'klipy' ? null : 'klipy')} style="height:30px;align-self:flex-start;margin-top:-12px" />
        {#if help === 'klipy'}<Guide topic="klipy" />{/if}
      {/if}
    {/if}
    {#if admin.error}
      <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.danger)}">{admin.error}</div>
    {/if}
  {/if}
  {#snippet logout()}
    <Btn tone="danger" glyph={icons.SIGN_OUT} text="Sair" onclick={() => void hooks.logout()} />
  {/snippet}
  {@render action('Sair da conta', 'Encerra a sessão neste computador.', logout)}
  <ShellRule />
  <div style="display:flex;align-items:center;gap:8px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
    <img src="/brand.png" alt="" draggable="false" style="width:18px;height:18px;flex-shrink:0;object-fit:contain" />
    Telinha {app.info.version} · WebRTC via Cloudflare Realtime · H.264 + Opus
  </div>
</div>
