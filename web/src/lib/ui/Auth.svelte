<!-- The sign-in screen (`auth.rs`'s `auth_view`): login, invite registration, password
     recovery and the first (bootstrap) account, over two slow-drifting colour washes. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../state.svelte';
  import { auth, focusField, keepServer, selectServer, submitAuth, switchAuth, switchEntry } from '../auth.svelte';
  import { serverHost } from '../server';
  import { deployCommunity, goStage, inspectToken, nextStage, previousStage, setup, type Stage } from '../community.svelte';
  import CommunityGuide from './guide/CommunityGuide.svelte';
  import { clock, easeOutCubic, pulseValue, useClock } from '../anim.svelte';
  import { FONT, FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss, glowCss, gradient } from '../style';
  import * as icons from '../icons';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import TextField from './TextField.svelte';

  useClock();
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const anim = $derived(easeOutCubic(auth.anim));
  const busy = $derived(app.loading || auth.recoveryPending);
  const mode = $derived(auth.mode);
  const registering = $derived(mode === 'Register' || mode === 'Bootstrap');
  const account = $derived(auth.entry === 'account');

  const stageHeading: Record<Stage, [string, string]> = {
    intro: ['Criar minha comunidade', 'Ela roda na sua própria conta da Cloudflare, de graça dentro dos limites dela. São três passos e uns cinco minutos.'],
    account: ['Crie sua conta na Cloudflare', 'Se você já tem uma, é só entrar nela e continuar.'],
    images: ['Imagens no chat', 'Escolha agora como a comunidade começa. Dá para mudar depois, nas configurações.'],
    storage: ['Ative o R2', 'É o armazenamento da Cloudflare que guarda as imagens do chat.'],
    token: ['Crie o token', 'É a chave que deixa o Telinha montar a comunidade na sua conta.'],
    confirm: ['Tudo pronto para criar', 'Confira os dados e crie a comunidade.'],
  };
  const stageAction: Record<Stage, string> = { intro: 'Começar', account: 'Já tenho a conta', images: 'Continuar', storage: 'Já ativei o R2', token: 'Verificar token', confirm: 'Criar comunidade' };

  const heading = $derived.by(() => {
    switch (mode) {
      case 'Login':
        return ['Bem-vindo de volta', 'Entre para ver o que seus amigos estão transmitindo.'];
      case 'Recover':
        return ['Recuperar minha conta', 'Use seu usuário de login (não o nome de exibição) e o código que você guardou.'];
      case 'Register':
        return ['Criar conta', 'Você precisa de um convite de um grupo.'];
      case 'Community':
        if (app.configured) {
          return account
            ? ['Trocar de comunidade', 'Digite o endereço da comunidade ou escolha uma em que você já entrou.']
            : ['Trocar de comunidade', 'Cole o link de um convite ou escolha uma comunidade em que você já entrou.'];
        }
        return account
          ? ['Bem-vindo de volta', 'Digite o endereço da sua comunidade e entre com seu usuário e senha. Não precisa de convite.']
          : ['Bem-vindo ao Telinha', 'Cole o link do convite que você recebeu para criar sua conta numa comunidade.'];
      case 'Create':
        if (setup.working) return ['Montando a comunidade', 'Leva um ou dois minutos. Um endereço novo pode demorar um pouco mais para entrar no ar.'];
        if (setup.stage === 'confirm' && setup.account?.deployed) return ['Atualizar a comunidade', 'Confira os dados e atualize o servidor. Nada do que já existe é apagado.'];
        return stageHeading[setup.stage];
      default:
        return auth.owner
          ? ['Criar a conta do dono', 'A comunidade está no ar. Agora crie a sua conta: ela será a dona.']
          : ['Criar primeira conta', 'Configure o administrador do servidor.'];
    }
  });
  const submitLabel = $derived.by(() => {
    if (mode === 'Create') return setup.stage === 'confirm' && setup.account?.deployed ? 'Atualizar comunidade' : stageAction[setup.stage];
    return mode === 'Login' ? 'Entrar' : mode === 'Recover' ? 'Redefinir senha' : mode === 'Community' ? 'Continuar' : 'Criar conta';
  });

  function submit() {
    if (mode !== 'Create') return void submitAuth();
    if (setup.stage === 'confirm') void deployCommunity();
    else if (setup.stage === 'token') void inspectToken();
    else nextStage();
  }

  function leaveCreate() {
    if (setup.working) return;
    app.error = null;
    if (!previousStage()) switchAuth('Community');
  }
  const others = $derived(app.servers.filter((server) => server !== app.server));
  const positive = $derived(app.error?.startsWith('Senha redefinida') ?? false);
  const errorColor = $derived(positive ? p.green : p.danger);

  let width = $state(0);
  let height = $state(0);
  let form = $state<HTMLElement | null>(null);
  let scroller = $state<HTMLElement | null>(null);
  $effect(() => {
    void setup.stage;
    void setup.working;
    void mode;
    scroller?.scrollTo({ top: 0 });
  });
  const drift = $derived(pulseValue(t, 0.05));

  onMount(() => {
    if (!app.configured || app.picking) auth.mode = 'Community';
    focusField(auth.mode === 'Community' ? 'target' : 'username');
  });

  /** Tab cycles through the form's fields (`cycle_field`). */
  function key(e: KeyboardEvent) {
    if (e.key !== 'Tab' || !form) return;
    const fields = [...form.querySelectorAll<HTMLInputElement>('input')];
    if (fields.length === 0) return;
    e.preventDefault();
    const i = fields.indexOf(document.activeElement as HTMLInputElement);
    const next = e.shiftKey ? (i <= 0 ? fields.length - 1 : i - 1) : (i + 1) % fields.length;
    fields[next].focus();
  }
</script>

{#snippet segmented(labels: string[], selected: number, pick: (i: number) => void)}
  <div
    class="segmented"
    style="border-radius:{rad(11)}px;background:{withAlpha(p.base, 0.45)};border:1px solid {rgba(p.glass_border)};--hover-bg:{hover(p)};--hover-fg:{rgb(p.text)}"
  >
    {#each labels as text, i (i)}
      {@const on = i === selected}
      <div
        class="seg pointer"
        class:on
        role="button"
        tabindex="-1"
        onclick={() => pick(i)}
        onkeydown={() => {}}
        style="border-radius:{rad(8)}px;font-size:{ts(FONT_SM)}px;font-weight:{on ? 600 : 500};color:{rgb(on ? p.text : p.muted)};{on ? `background:${rgb(p.elevated)};border:1px solid ${withAlpha(p.accent, 0.5)};box-shadow:${elevationCss(0.35)};` : ''}"
      >
        {text}
      </div>
    {/each}
  </div>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="rel" style="width:100%;height:100%" bind:clientWidth={width} bind:clientHeight={height} onkeydown={key}>
  <div
    class="inset0"
    style="background:{gradient(150 + drift * 30, withAlpha(p.accent, 0.18), 0, withAlpha(p.accent, 0), 0.55, width, height)}"
  ></div>
  <div
    class="inset0"
    style="background:{gradient(330 - drift * 30, withAlpha(p.purple, 0.1), 0, withAlpha(p.purple, 0), 0.5, width, height)}"
  ></div>
  <div class="scroll scroll-y" bind:this={scroller}>
    <div class="mid">
      <div
        bind:this={form}
        class="form"
        style="width:{mode === 'Create' ? 560 : 420}px;opacity:{anim};margin-top:{(1 - anim) * 24}px;border-radius:{rad(20)}px;background:{rgba(p.glass_panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)}"
      >
        <div class="head">
          <div
            class="center"
            style="width:64px;height:64px;border-radius:{rad(20)}px;background:{withAlpha(p.accent, 0.12)};border:1px solid {withAlpha(p.accent, 0.3)};box-shadow:{glowCss(p.accent, 0.25 + 0.2 * pulseValue(t, 0.4), 28)}"
          >
            <div class="brand"><img src="/brand.png" alt="" width="40" height="40" style="object-fit:contain" /></div>
          </div>
          <div style="margin-top:4px;font-size:{ts(22)}px;font-weight:700;color:{rgb(p.text)}">{heading[0]}</div>
          <div style="text-align:center;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">{heading[1]}</div>
        </div>

        {#if mode === 'Login' || mode === 'Register'}
          {@render segmented(['Entrar', 'Tenho um convite'], mode === 'Register' ? 1 : 0, (i) => switchAuth(i === 0 ? 'Login' : 'Register'))}
        {:else if mode === 'Community'}
          {@render segmented(['Tenho um convite', 'Já tenho uma conta'], account ? 1 : 0, (i) => switchEntry(i === 0 ? 'invite' : 'account'))}
        {/if}

        {#if mode === 'Community'}
          <TextField
            id="auth-target"
            label={account ? 'ENDEREÇO DA COMUNIDADE' : 'LINK DO CONVITE'}
            placeholder={account ? 'suacomunidade.workers.dev' : 'https://…/i/…'}
            glyph={account ? icons.PEOPLE : icons.LINK}
            secret={false}
            bind:value={auth.target}
            onenter={submitAuth}
          />
          {#if account}
            <div style="margin-top:-8px;font-size:{ts(FONT_SM)}px;line-height:1.45;color:{rgb(p.muted)}">
              O endereço aparece em Configurações → Minha conta → Comunidade, no aparelho em que você já entrou. Também pode colar um convite dessa comunidade.
            </div>
          {/if}
          {#if others.length > 0}
            <div class="servers">
              <div style="font-size:{ts(10.5)}px;font-weight:700;color:{rgb(p.muted)}">SUAS COMUNIDADES</div>
              {#each others as server (server)}
                <div
                  class="server pointer"
                  role="button"
                  tabindex="-1"
                  onclick={() => selectServer(server)}
                  onkeydown={() => {}}
                  style="border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.45)};border:1px solid {rgba(p.glass_border)};--hover-bg:{hover(p)}"
                >
                  <Icon glyph={icons.PEOPLE} size={13} />
                  <div class="truncate" style="flex:1 1 0%;min-width:0;font-size:{ts(FONT)}px">{serverHost(server)}</div>
                </div>
              {/each}
            </div>
          {/if}
        {:else if mode === 'Create'}
          <CommunityGuide onsubmit={submit} />
        {:else}
        <TextField id="auth-username" label="USUÁRIO" placeholder="Seu nome de usuário" glyph={icons.PERSON} secret={false} bind:value={auth.username} onenter={submitAuth} />
        {#if registering}
          <TextField id="auth-display" label="NOME DE EXIBIÇÃO" placeholder="Como você quer aparecer" glyph={icons.PERSON} secret={false} bind:value={auth.displayName} onenter={submitAuth} />
        {/if}
        {#if mode === 'Recover'}
          <TextField id="auth-recovery" label="CÓDIGO DE RECUPERAÇÃO" placeholder="Cole seu código de recuperação" glyph={icons.KEY} secret={true} bind:value={auth.recoveryInput} onenter={submitAuth} />
        {/if}
        <TextField id="auth-password" label={mode === 'Recover' ? 'NOVA SENHA · MÍNIMO 8 CARACTERES' : 'SENHA'} placeholder="Sua senha" glyph={icons.LOCK} secret={true} bind:value={auth.password} onenter={submitAuth} />
        {#if mode === 'Recover'}
          <TextField id="auth-confirm" label="CONFIRMAR NOVA SENHA" placeholder="Repita a nova senha" glyph={icons.LOCK} secret={true} bind:value={auth.passwordConfirm} onenter={submitAuth} />
        {/if}
        {#if registering && !(mode === 'Bootstrap' && auth.owner)}
          <TextField id="auth-invite" label={mode === 'Bootstrap' ? 'TOKEN DE BOOTSTRAP' : 'CONVITE'} placeholder={mode === 'Bootstrap' ? 'Cole seu código aqui' : 'Cole o link do convite'} glyph={icons.KEY} secret={true} bind:value={auth.invite} onenter={submitAuth} />
        {/if}
        {/if}

        {#if app.error}
          <div
            class="error"
            style="border-radius:{rad(10)}px;background:{withAlpha(errorColor, 0.1)};border:1px solid {withAlpha(errorColor, 0.4)}"
          >
            <div style="margin-top:1px;color:{rgb(errorColor)}">
              <Icon glyph={positive ? icons.SUCCESS : icons.ERROR} size={13} />
            </div>
            <div style="flex:1 1 0%;min-width:0;font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.text)}">{app.error}</div>
          </div>
        {/if}

        {#if mode === 'Create' && setup.working}
          <div></div>
        {:else if busy}
          <Btn tone="primary" onclick={submit} style="height:44px;font-size:{ts(14)}px;opacity:0.85">
            <LoadingDots color={0xffffff} />
          </Btn>
        {:else}
          <Btn tone="primary" text={submitLabel} onclick={submit} style="height:44px;font-size:{ts(14)}px" />
        {/if}

        {#if mode === 'Create'}
          {#if !setup.working}
            {#if setup.stage === 'intro'}
              <Btn tone="secondary" glyph={icons.KEY} text="Já tenho um token" onclick={() => goStage('token')} style="height:36px" />
            {/if}
            <Btn tone="ghost" glyph={icons.BACK} text="Voltar" onclick={leaveCreate} style="height:30px" />
          {/if}
        {:else if mode === 'Community'}
          <Btn tone="secondary" glyph={icons.ADD} text="Criar minha comunidade" onclick={() => switchAuth('Create')} style="height:36px" />
          {#if app.configured}
            <Btn tone="ghost" glyph={icons.BACK} text="Voltar" onclick={keepServer} style="height:30px" />
          {/if}
        {:else if mode === 'Register'}
          <div></div>
        {:else if mode === 'Login'}
          <Btn tone="ghost" text="Esqueci minha senha" onclick={() => switchAuth('Recover')} style="height:30px" />
        {:else}
          <Btn tone="ghost" glyph={icons.BACK} text="Voltar para o login" onclick={() => switchAuth('Login')} style="height:30px" />
        {/if}
        {#if app.server && (mode === 'Login' || mode === 'Register')}
          <div class="community" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)};border-top:1px solid {rgba(p.glass_border)}">
            <div class="truncate" style="flex:1 1 0%;min-width:0">Comunidade: {serverHost(app.server)}</div>
            <Btn tone="ghost" text="Trocar" onclick={() => switchAuth('Community')} style="height:26px;padding:0 8px" />
          </div>
        {/if}
      </div>
    </div>
    <div class="foot" style="font-size:{ts(FONT_SM - 1)}px;color:{rgb(p.muted)};opacity:{anim}">
      Sua tela e seus amigos, no mesmo lugar.
    </div>
  </div>
</div>

<style>
  .scroll {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 16px;
  }
  .mid {
    margin-block: auto;
    flex-shrink: 0;
    max-width: 100%;
  }
  .form {
    max-width: 100%;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 24px;
  }
  .head {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding-bottom: 4px;
  }
  .brand {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    overflow: hidden;
  }
  .segmented {
    padding: 3px;
    display: flex;
    gap: 3px;
  }
  .seg {
    flex: 1 1 0%;
    height: 30px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .seg:not(.on):hover {
    color: var(--hover-fg) !important;
    background: var(--hover-bg);
  }
  .servers {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .server {
    height: 38px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .server:hover {
    background: var(--hover-bg) !important;
  }
  .community {
    padding-top: 12px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .error {
    padding: 10px 12px;
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .foot {
    flex-shrink: 0;
    padding: 12px 0;
  }
</style>
