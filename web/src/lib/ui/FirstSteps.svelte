<script lang="ts">
  import { app } from '../state.svelte';
  import { friends } from '../friends.svelte';
  import { profile } from '../profile.svelte';
  import { FONT, FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const hasFriend = $derived(app.friends.list.friends.length > 0);
  const hasGroup = $derived(app.account.groups.length > 0);
  const hasPhoto = $derived((app.account.user?.avatar_version ?? 0) > 0);
  const steps = $derived([
    { label: 'Adicione um amigo', detail: 'Cada amigo ganha uma conversa privada só de vocês.', done: hasFriend, icon: line.USER_PLUS, run: () => friends.setTab('Add') },
    { label: 'Crie ou entre em um grupo', detail: 'Grupos têm canais de texto e palcos para transmitir.', done: hasGroup, icon: line.USERS, run: () => friends.openCreateGroup() },
    { label: 'Coloque sua foto', detail: 'Assim seus amigos sabem quem é quem.', done: hasPhoto, icon: line.USER_CHECK, run: () => profile.openProfile() }
  ]);
  const visible = $derived(!app.settings.first_steps_hidden && (!hasFriend || !hasGroup));
  const doneCount = $derived(steps.filter((step) => step.done).length);

  function hide() {
    app.settings.first_steps_hidden = true;
    app.saveSettings();
  }
</script>

{#if visible}
  <div class="card" style="border-radius:{rad(14)}px;background:{withAlpha(p.accent, 0.08)};border:1px solid {withAlpha(p.accent, 0.22)}">
    <div class="head">
      <div class="grow">
        <div style="font-size:{ts(FONT + 2)}px;font-weight:600;color:{rgb(p.text)}">Primeiros passos</div>
        <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{doneCount} de {steps.length} prontos</div>
      </div>
      <div class="x center" role="presentation" use:tip={'Esconder'} onclick={hide} style="--hover:{hover(p)}">
        <LineIcon name={line.X} size={15} color={rgb(p.muted)} />
      </div>
    </div>
    <div class="bar" style="background:{rgba(p.glass_elevated)}"><div style="width:{(doneCount / steps.length) * 100}%;height:100%;border-radius:9999px;background:{rgb(p.accent)}"></div></div>
    {#each steps as step (step.label)}
      <div class="step" class:done={step.done} role="presentation" onclick={step.done ? undefined : step.run} style="border-radius:{rad(9)}px;--hover:{hover(p)}">
        <div class="mark center" style="background:{step.done ? rgb(p.green) : rgba(p.glass_elevated)}">
          <LineIcon name={step.done ? line.CHECK : step.icon} size={15} color={step.done ? '#ffffff' : rgb(p.text)} />
        </div>
        <div class="grow" style="min-width:0">
          <div style="font-size:{ts(FONT)}px;font-weight:600;color:{rgb(p.text)};{step.done ? 'text-decoration:line-through;opacity:0.6' : ''}">{step.label}</div>
          {#if !step.done}<div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{step.detail}</div>{/if}
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .card {
    flex-shrink: 0;
    margin-bottom: 12px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px;
  }
  .x {
    width: 26px;
    height: 26px;
    border-radius: var(--ctl-sm);
    cursor: pointer;
  }
  .x:hover {
    background: var(--hover);
  }
  .bar {
    height: 4px;
    margin: 6px 4px;
    border-radius: 9999px;
    overflow: hidden;
  }
  .step {
    padding: 6px;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }
  .step:not(.done):hover {
    background: var(--hover);
  }
  .step.done {
    cursor: default;
  }
  .mark {
    width: 30px;
    height: 30px;
    flex-shrink: 0;
    border-radius: var(--ctl-sm);
  }
</style>
