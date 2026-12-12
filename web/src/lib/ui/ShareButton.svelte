<!-- Start/stop sharing, shown in the header of groups and private conversations
     (`room::share_button`). -->
<script lang="ts">
  import { app, isDm } from '../state.svelte';
  import { readableName, rgb } from '../theme';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { stage, keysShown } from '../stage.svelte';
  import Btn from './Btn.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';

  const p = $derived(app.palette);
  const compact = $derived(app.layout.columns.content < 540);
  const preparing = $derived(app.account.loading && stage.share.running && !app.rooms.sharing);
  const otherRoom = $derived(app.rooms.sharingGroup !== (app.rooms.selected?.id ?? null));
  const otherChannel = $derived(
    !otherRoom && !!app.rooms.selected && !isDm(app.rooms.selected) && app.rooms.sharingChannel != null && app.rooms.sharingChannel !== app.rooms.stageChannelId(),
  );
  // Restricted stage: only some roles may share here.
  const locked = $derived.by(() => {
    if (app.rooms.sharing) return null;
    const channel = app.rooms.currentStreamChannel();
    return channel && !app.rooms.canTalk(channel) ? channel : null;
  });
  const label = $derived(compact ? '' : otherRoom ? 'Parar (em outra sala)' : otherChannel ? 'Parar (em outro canal)' : 'Parar transmissão');
  const tip = $derived({
    text: app.rooms.sharing ? 'Encerrar sua transmissão' : app.friends.dmPartner() ? 'Só este amigo vai poder assistir' : 'Escolher tela e áudio',
    keys: keysShown('compartilhar'),
  });
  const narrow = $derived(compact ? 'width:32px;padding:0;' : '');
</script>

{#if preparing}
  <Btn tone="secondary" {tip} onclick={() => stage.share.toggle()} style="height:30px;{compact ? '' : 'width:150px;'}">
    <LoadingDots color={p.accent} />
    {#if !compact}Preparando{/if}
  </Btn>
{:else if app.rooms.sharing}
  <Btn tone="danger" glyph={icons.STOP} text={label} {tip} onclick={() => stage.share.toggle()} style="height:30px;{narrow}" />
{:else if locked}
  <!-- No click: it only tells why. -->
  <Btn
    tone="secondary"
    tip={`Só alguns cargos podem transmitir em ${locked.name}`}
    style="height:30px;opacity:0.6;{narrow}"
  >
    <LineIcon name={line.LOCK} size={15} color={rgb(p.muted)} />
    {#if !compact}Compartilhar tela{/if}
  </Btn>
{:else}
  <Btn tone="primary" {tip} onclick={() => stage.share.toggle()} style="height:30px;{narrow}">
    <LineIcon name={line.SHARE} size={15} color={rgb(readableName(0xffffff, p.accent))} />
    {#if !compact}Compartilhar tela{/if}
  </Btn>
{/if}
