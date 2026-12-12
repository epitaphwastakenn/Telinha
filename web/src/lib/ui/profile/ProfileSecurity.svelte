<!-- Password and recovery (`profile::security_editor`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { profile } from '../../profile.svelte';
  import { FONT_SM, rgb, ts } from '../../theme';
  import * as icons from '../../icons';
  import Btn from '../Btn.svelte';
  import ProfileField from './ProfileField.svelte';

  const p = $derived(app.palette);
</script>

<div class="col" style="gap:12px">
  <div style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
    Seu usuário de login é @{app.account.user?.username}. Gere e guarde um código para recuperar sua conta. Gerar outro invalida o anterior.
  </div>
  <ProfileField field="Password" bind:value={profile.password} label="Senha atual" placeholder="Sua senha" secret glyph={icons.LOCK} />
  <div style="display:flex">
    <Btn
      glyph={icons.KEY}
      text={profile.recovery_pending ? 'Gerando…' : 'Gerar novo código'}
      tone="secondary"
      onclick={() => profile.renewRecoveryCode()}
    />
  </div>
</div>
