<script lang="ts">
  import { app } from '../state.svelte';
  import { rgb } from '../theme';
  import { line } from '../icons';
  import { stage } from '../stage.svelte';
  import Btn from './Btn.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';

  const p = $derived(app.palette);
  const camera = stage.camera;
  const elsewhere = $derived(camera.on && camera.room !== (app.rooms.selected?.id ?? null));
  const locked = $derived.by(() => {
    if (camera.on || app.rooms.sharing) return null;
    const channel = app.rooms.currentStreamChannel();
    return channel && !app.rooms.canTalk(channel) ? channel : null;
  });
  const tip = $derived(
    camera.on
      ? elsewhere
        ? 'Desligar a câmera (ligada em outra sala)'
        : 'Desligar a câmera'
      : locked
        ? `Só alguns cargos podem transmitir em ${locked.name}`
        : app.rooms.sharing
          ? 'Ligar a câmera sobre a sua tela'
          : app.friends.dmPartner()
            ? 'Ligar a câmera só para este amigo'
            : 'Ligar a câmera',
  );
</script>

{#if app.info.features.camera || camera.on}
  {#if camera.starting}
    <Btn tone="secondary" {tip} onclick={() => camera.toggle()} style="height:30px;width:44px;padding:0">
      <LoadingDots color={p.accent} />
    </Btn>
  {:else if camera.on}
    <Btn tone="danger" {tip} onclick={() => camera.toggle()} style="height:30px;width:32px;padding:0">
      <LineIcon name={line.VIDEO_OFF} size={15} color="#ffffff" />
    </Btn>
  {:else if locked}
    <Btn tone="secondary" {tip} style="height:30px;width:32px;padding:0;opacity:0.6">
      <LineIcon name={line.VIDEO} size={15} color={rgb(p.muted)} />
    </Btn>
  {:else}
    <Btn tone="secondary" {tip} onclick={() => camera.toggle()} style="height:30px;width:32px;padding:0">
      <LineIcon name={line.VIDEO} size={15} color={rgb(p.text)} />
    </Btn>
  {/if}
{/if}
