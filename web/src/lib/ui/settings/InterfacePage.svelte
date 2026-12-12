<!-- Configurações → Interface: text, corners, density and animations (`interface_page`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { invoke } from '../../api';
  import { settingsUi } from '../../settings.svelte';
  import { APP_FONTS } from '../../fonts';
  import * as icons from '../../icons';
  import { FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Btn from '../Btn.svelte';
  import GroupGlyph from '../GroupGlyph.svelte';
  import SliderBar from '../SliderBar.svelte';
  import Card from './Card.svelte';
  import ChoiceRow from './ChoiceRow.svelte';
  import RowText from './RowText.svelte';
  import ToggleRow from './ToggleRow.svelte';

  const p = $derived(app.palette);
  const s = $derived(app.settings);
  const save = (change: () => void) => {
    change();
    app.saveSettings();
  };
  let autostart = $state(false);

  $effect(() => {
    if (!app.layout.mobile) void invoke<boolean>('autostart_get').then((on) => (autostart = on));
  });

  function toggleAutostart() {
    const next = !autostart;
    void invoke('autostart_set', { on: next }).then(() => (autostart = next));
  }
</script>

<div style="display:flex;flex-direction:column;gap:16px">
  <div
    style="padding:16px;border-radius:{rad(14)}px;background:{withAlpha(p.base, 0.5)};border:1px solid {rgba(p.glass_border)};display:flex;align-items:center;gap:12px"
  >
    <GroupGlyph name="Prévia" size={40} />
    <div style="flex:1 1 0%;min-width:0">
      <div style="font-size:{ts(15)}px;font-weight:600">Noite de filmes</div>
      <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">4 online · 1 ao vivo</div>
    </div>
    <Btn tone="primary" glyph={icons.SCREEN} text="Compartilhar" />
  </div>
  {#if !app.layout.mobile}
    <Card gap={0}>
      <ToggleRow
        title="Manter na bandeja ao fechar"
        description="O X esconde o Telinha perto do relógio, e ele continua avisando das mensagens. Para sair de vez, use o botão direito no ícone."
        on={s.close_to_tray}
        toggle={() => (app.settings.close_to_tray = !app.settings.close_to_tray)}
      />
      <ToggleRow
        title="Iniciar com o Windows"
        description="Abre escondido na bandeja quando você liga o computador."
        on={autostart}
        toggle={toggleAutostart}
      />
    </Card>
  {/if}
  <Card>
    <RowText title="Tamanho do texto" description="Ajusta todos os textos do app." />
    <SliderBar kind="TextScale" label="{s.text_scale}%" />
  </Card>
  <Card>
    <ChoiceRow
      title="Fonte do app"
      description={app.layout.mobile ? 'Os textos do Telinha.' : 'Os textos do Telinha. As fontes vêm com o Windows.'}
      id="app-font"
      items={APP_FONTS.map(([label]) => label)}
      selected={s.app_font}
      onpick={(i) => save(() => (app.settings.app_font = i))}
    />
    <div style="height:1px;background:{rgba(p.glass_border)}"></div>
    <ChoiceRow
      title="Estilo do chat"
      description="Mensagens agrupadas com foto e nome, linhas compactas, ou balões como num celular."
      id="chat-style"
      items={['Agrupado', 'Compacto', 'Balões']}
      selected={Math.min(s.chat_style, 2)}
      onpick={(i) => save(() => (app.settings.chat_style = i))}
    />
  </Card>
  <Card>
    <ChoiceRow
      title="Cantos"
      description="O quanto botões, cartões e janelas são arredondados."
      id="corners"
      items={['Retos', 'Suaves', 'Arredondados']}
      selected={s.corners}
      onpick={(i) => save(() => (app.settings.corners = i))}
    />
  </Card>
  <Card>
    <ChoiceRow
      title="Densidade"
      description="Altura das linhas nas listas de grupos e pessoas."
      id="density"
      items={['Compacta', 'Confortável', 'Espaçosa']}
      selected={s.density}
      onpick={(i) => save(() => (app.settings.density = i))}
    />
  </Card>
  <Card gap={0}>
    <div style="padding-bottom:12px">
      <ChoiceRow
        title="Animações"
        description="Velocidade das transições. Desligue para reduzir movimento."
        id="motion"
        items={['Desligadas', 'Rápidas', 'Normais', 'Lentas']}
        selected={s.motion}
        onpick={(i) => save(() => (app.settings.motion = i))}
      />
    </div>
    {#if s.motion !== 0}
      <ToggleRow
        title="Animações discretas"
        description="Sem pulos, piscadas ou brilhos chamativos: tudo só desliza e aparece com calma, e as artes de perfil se movem mais devagar."
        on={s.calm_motion}
        toggle={() => (app.settings.calm_motion = !app.settings.calm_motion)}
      />
    {/if}
  </Card>
  <Card gap={0}>
    <div style="padding-bottom:12px">
      <ChoiceRow
        title="Luz ambiente"
        description="Luzes suaves na cor de destaque e em tons vizinhos, que passeiam devagar atrás do vidro e ficam mais fortes quando tem alguém ao vivo."
        id="ambient-light"
        items={['Desligada', 'Suave', 'Média', 'Forte']}
        selected={s.ambient ? Math.min(Math.max(s.ambient_level, 1), 3) : 0}
        onpick={(i) =>
          save(() => {
            app.settings.ambient = i > 0;
            if (i > 0) app.settings.ambient_level = i;
          })}
      />
    </div>
    {#if !app.layout.mobile}
    <ToggleRow
      title="Barra de status"
      description="Mostra qualidade da transmissão e uso de dados no rodapé."
      on={s.status_bar}
      toggle={() => (app.settings.status_bar = !app.settings.status_bar)}
    />
    {/if}
    <ToggleRow
      title={app.layout.mobile ? 'Bordas e placas paradas' : 'Bordas e placas só no hover'}
      description={app.layout.mobile
        ? 'Nas listas e no chat, bordas de avatar e placas de nome ficam paradas. Deixa o Telinha mais leve e gasta menos bateria. Cartões de perfil sempre animam.'
        : 'Nas listas e no chat, bordas de avatar e placas de nome ficam paradas e só animam com o mouse em cima. Deixa o Telinha mais leve. Cartões de perfil sempre animam.'}
      on={s.still_art}
      toggle={() => (app.settings.still_art = !app.settings.still_art)}
    />
    {#if !app.layout.mobile}
    <ToggleRow
      title="Painel de pessoas expandido"
      description="Também pelo atalho de teclado (veja em Atalhos) ou arrastando a borda."
      on={app.layout.membersOpen}
      toggle={() => app.layout.toggleMembers()}
    />
    {/if}
  </Card>
  <div style="display:flex;justify-content:flex-end">
    <Btn tone="ghost" glyph={icons.REFRESH} text="Restaurar padrões" onclick={() => settingsUi.resetInterface()} />
  </div>
</div>
