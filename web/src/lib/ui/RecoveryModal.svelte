<!-- The recovery code, shown once (`auth.rs`'s `recovery_modal`, priority 2000): it stays over
     everything, taking the keyboard too, until "Já guardei". -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../state.svelte';
  import { auth } from '../auth.svelte';
  import { toast } from '../toasts.svelte';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import * as icons from '../icons';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';

  const p = $derived(app.palette);
  const code = $derived(auth.recoveryCode ?? '');
  const username = $derived(app.account.user?.username ?? auth.username.trim());

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
    } catch (e) {
      console.error('clipboard', e);
    }
    if (app.account.user) toast('success', 'Código copiado.');
  }

  // Keys do nothing while it is up (`if self.recovery_code.is_some() { return }`).
  onMount(() => {
    (document.activeElement as HTMLElement | null)?.blur();
    const swallow = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    addEventListener('keydown', swallow, true);
    return () => removeEventListener('keydown', swallow, true);
  });
</script>

<div class="overlay" style="background:{withAlpha(0, 0.7)}">
  <div
    class="panel"
    style="border-radius:{rad(18)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};color:{rgb(p.text)}"
  >
    <div
      class="center"
      style="width:48px;height:48px;border-radius:{rad(14)}px;background:{withAlpha(0xf5b942, 0.15)};color:{rgb(0xf5b942)}"
    >
      <Icon glyph={icons.KEY} size={22} />
    </div>
    <div>
      <div style="font-size:{ts(20)}px;font-weight:600">Guarde seu código de recuperação</div>
      <div style="margin-top:4px;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">
        Ele permite recuperar a conta @{username} sem a senha e só aparece agora. Não compartilhe.
      </div>
    </div>
    <div
      class="code"
      style="border-radius:{rad(12)}px;background:{withAlpha(p.base, 0.6)};border:1px solid {rgba(p.glass_border)};font-size:{ts(15)}px"
    >
      {code}
    </div>
    <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Ao usá-lo ou gerar outro, o código anterior deixa de funcionar.</div>
    <div style="display:flex;gap:8px">
      <Btn tone="primary" glyph={icons.COPY} text="Copiar código" onclick={copy} style="flex:1 1 0%" />
      <Btn tone="secondary" glyph={icons.CHECK} text="Já guardei" onclick={() => (auth.recoveryCode = null)} style="flex:1 1 0%" />
    </div>
  </div>
</div>

<style>
  .overlay {
    position: absolute;
    inset: 0;
    z-index: 2000;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .panel {
    width: 480px;
    max-width: 100%;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .code {
    padding: 16px;
    font-family: Consolas, monospace;
    text-align: center;
  }
</style>
