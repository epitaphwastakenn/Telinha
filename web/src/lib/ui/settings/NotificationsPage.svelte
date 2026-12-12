<!-- Configurações → Notificações: Windows alerts, the taskbar and which messages alert
     (`notifications_page`). -->
<script lang="ts">
  import { invoke } from '../../api';
  import { app } from '../../state.svelte';
  import { timeLeft } from '../../roomMenu.svelte';
  import { roomTitle } from '../../alerts.svelte';
  import * as icons from '../../icons';
  import Btn from '../Btn.svelte';
  import Segmented from '../Segmented.svelte';
  import Card from './Card.svelte';
  import RowText from './RowText.svelte';
  import ToggleRow from './ToggleRow.svelte';

  const s = $derived(app.settings);
  const mutedRooms = $derived.by(() => {
    void app.account.minute;
    const now = Date.now();
    return Object.entries(app.settings.muted_rooms).filter(([, until]) => until === 0 || until > now).map(([room, until]) => ({ room, until, name: roomTitle(room) }));
  });

  /** "Mostrar exemplo": a sample Windows alert, the way messages arrive. */
  function showExample() {
    const user = app.account.user;
    const avatar = user && user.avatar_version > 0 ? [user.id, user.avatar_version] : null;
    void invoke('notify_show', {
      room: '',
      title: 'Telinha',
      body: 'É assim que as mensagens avisam quando o app está em segundo plano.',
      avatar,
    }).catch(() => {});
  }
</script>

<div style="display:flex;flex-direction:column;gap:16px">
  <Card gap={0}>
    <ToggleRow
      title={app.layout.mobile ? 'Notificações' : 'Notificações do Windows'}
      description={app.layout.mobile
        ? 'Um aviso do celular quando chega mensagem com o Telinha em segundo plano.'
        : 'Um aviso no canto da tela quando chega mensagem com o Telinha em segundo plano. Clique nele para abrir a conversa.'}
      on={s.desktop_alerts}
      toggle={() => (app.settings.desktop_alerts = !app.settings.desktop_alerts)}
    />
    <!-- A phone has no taskbar. -->
    {#if !app.layout.mobile}
    <ToggleRow
      title="Piscar na barra de tarefas"
      description="O botão do Telinha fica piscando em laranja até você voltar para o app."
      on={s.taskbar_flash}
      toggle={() => (app.settings.taskbar_flash = !app.settings.taskbar_flash)}
    />
    <ToggleRow
      title="Contador na barra de tarefas"
      description="Um selo vermelho com as mensagens não lidas sobre o ícone, como no Discord."
      on={s.taskbar_badge}
      toggle={() => (app.settings.taskbar_badge = !app.settings.taskbar_badge)}
    />
    {/if}
  </Card>
  <Card gap={0}>
    <ToggleRow
      title="Avisar quando alguém entrar ao vivo"
      description="Um aviso quando um amigo ou alguém de um grupo começar a transmitir. Grupos silenciados ficam quietos."
      on={s.live_alerts}
      toggle={() => (app.settings.live_alerts = !app.settings.live_alerts)}
    />
    <ToggleRow
      title="Não perturbe"
      description="Sem sons, avisos do Windows nem pisca-pisca até você desligar. Os contadores continuam. Também fica na lua, ao lado do seu nome."
      on={app.account.dndOn()}
      toggle={() => app.account.setDnd(app.account.dndOn() ? false : null)}
    />
  </Card>
  {#if mutedRooms.length}
    <Card>
      <RowText title="Conversas silenciadas" description="Menções e respostas a você continuam avisando." />
      {#each mutedRooms as { room, until, name } (room)}
        <div style="display:flex;align-items:center;gap:12px">
          <div style="flex:1 1 0%;min-width:0">
            <RowText title={name} description={`Silenciada ${timeLeft(until)}`} />
          </div>
          <Btn tone="secondary" text="Reativar" onclick={() => app.account.unmuteRoom(room)} />
        </div>
      {/each}
    </Card>
  {/if}
  <Card>
    <RowText title="Mensagens de grupos" description="Conversas privadas, menções (@você) e respostas a você sempre avisam." />
    <Segmented
      items={['Todas as mensagens', 'Só menções e respostas']}
      selected={Math.min(s.group_alerts, 1)}
      onpick={(i) => {
        app.settings.group_alerts = i;
        app.saveSettings();
      }}
    />
  </Card>
  <Card>
    <div style="display:flex;align-items:center;gap:12px">
      <div style="flex:1 1 0%;min-width:0">
        <RowText title="Testar" description={app.layout.mobile ? 'Mostra um aviso de exemplo, do jeito que as mensagens chegam.' : 'Mostra um aviso de exemplo do Windows, do jeito que as mensagens chegam.'} />
      </div>
      <Btn tone="secondary" glyph={icons.BELL} text="Mostrar exemplo" onclick={showExample} />
    </div>
  </Card>
</div>
