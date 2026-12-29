<!-- Configurações → Transmissão: the defaults a stream opens with + Laser & Ping customization. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import {
    annotationSizes,
    audioModeSelected,
    laserStyles,
    laserTrailLengths,
    pingDurations,
    pingStyles,
    stagePalette,
    stage,
  } from '../../stage.svelte';
  import { bitrate, FPS_VALUES, RESOLUTIONS } from '../../settingsModel';
  import * as icons from '../../icons';
  import { FONT_SM, FONT_XS, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Icon from '../Icon.svelte';
  import Segmented from '../Segmented.svelte';
  import SliderBar from '../SliderBar.svelte';
  import Card from './Card.svelte';
  import ChoiceRow from './ChoiceRow.svelte';
  import RowText from './RowText.svelte';
  import ToggleRow from './ToggleRow.svelte';

  const p = $derived(app.palette);
  const s = $derived(app.settings);
  const kbps = $derived.by(() => {
    const [width, height] = RESOLUTIONS[s.share_resolution] ?? RESOLUTIONS[2];
    return bitrate(width, height, FPS_VALUES[s.share_fps] ?? 30, s.share_quality ?? 0, app.layout.mobile);
  });
  const qualityLevels = [1, 0, 2];
  const gbHour = $derived((kbps * 3600) / 8 / 1_000_000);
  const save = (change: () => void) => {
    change();
    app.saveSettings();
  };

  function hexOf(c: number): string {
    return '#' + (c & 0xffffff).toString(16).padStart(6, '0');
  }
</script>

<div style="display:flex;flex-direction:column;gap:16px">
  <Card gap={0}>
    <ToggleRow
      title="Esconder mensagens enquanto transmite"
      description="Com sua tela ao vivo, os avisos só dizem que chegou mensagem, sem nome nem texto, para ninguém ler suas conversas na transmissão."
      on={s.share_hide_previews}
      toggle={() => (app.settings.share_hide_previews = !app.settings.share_hide_previews)}
    />
    <ToggleRow
      title="Mostrar estatísticas no vídeo"
      description="Resolução, quadros por segundo e dados recebidos em cada transmissão. Também liga e desliga com a tecla I no palco."
      on={s.stream_stats}
      toggle={() => (app.settings.stream_stats = !app.settings.stream_stats)}
    />
  </Card>
  <Card>
    <ChoiceRow
      title="Nitidez"
      description="Resolução enviada para o grupo (aplica na hora se já estiver ao vivo)."
      id="default-res"
      items={['360p', '480p', '720p', '1080p', '1440p']}
      selected={s.share_resolution}
      onpick={(i) => stage.share.setLiveResolution(i)}
    />
  </Card>
  <Card>
    <ChoiceRow
      title="Movimento"
      description="Quadros por segundo (aplica na hora se já estiver ao vivo)."
      id="default-fps"
      items={['15 FPS', '30 FPS', '60 FPS']}
      selected={s.share_fps}
      onpick={(i) => stage.share.setLiveFps(i)}
    />
  </Card>
  <Card>
    <ChoiceRow
      title="Uso de internet"
      description="Quanto da sua conexão a transmissão ocupa (aplica na hora se já estiver ao vivo). Sem ninguém assistindo, o envio cai sozinho para quase zero."
      id="default-quality"
      items={['Econômico', 'Equilibrado', 'Máxima']}
      selected={qualityLevels.indexOf(s.share_quality ?? 0)}
      onpick={(i) => save(() => (app.settings.share_quality = qualityLevels[i] ?? 0))}
    />
  </Card>
  <Card>
    <ChoiceRow
      title="Áudio"
      description="O que o grupo escuta junto com sua tela (aplica na hora se já estiver ao vivo)."
      id="default-audio"
      items={['Sem áudio', 'Todos os apps', 'Escolher apps', 'Tocando agora']}
      selected={s.share_audio}
      onpick={(i) => {
        stage.share.setLiveAudioMode(i);
        if (app.rooms.sharing && i === audioModeSelected && stage.share.audioSelected.length === 0) {
          stage.share.openLiveModal();
        }
      }}
    />
  </Card>

  <!-- Laser & Ping customization -->
  <Card>
    <div style="display:flex;flex-direction:column;gap:14px">
      <div style="display:flex;align-items:center;justify-content:space-between;gap:16px;flex-wrap:wrap">
        <RowText
          title="Cor do seu laser, ping e desenho"
          description="Escolha uma cor fixa para seus desenhos, pings e apontador laser ou use automaticamente a cor do seu perfil."
        />
        <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap">
          <button
            type="button"
            class="auto-color-btn"
            onclick={() =>
              save(() => {
                app.settings.annotation_color = null;
              })}
            style="height:28px;padding:0 10px;border-radius:{rad(8)}px;font-size:{ts(FONT_XS)}px;font-weight:600;background:{s.annotation_color === null ? withAlpha(p.accent, 0.22) : rgba(p.glass_elevated)};color:{rgb(s.annotation_color === null ? p.accent : p.text)};border:1px solid {s.annotation_color === null ? withAlpha(p.accent, 0.8) : rgba(p.glass_border)}"
          >
            Automática
          </button>
          {#each stagePalette as swatch (swatch)}
            {@const active = s.annotation_color === swatch}
            <button
              type="button"
              class="swatch-btn"
              aria-label="Cor {hexOf(swatch)}"
              onclick={() =>
                save(() => {
                  app.settings.annotation_color = swatch;
                })}
              style="width:22px;height:22px;border-radius:9999px;background:{rgb(swatch)};border:2px solid {active ? '#ffffff' : 'rgb(255 255 255 / 0.18)'};box-shadow:{active ? '0 0 0 2px ' + rgb(swatch) + ', 0 0 10px ' + rgb(swatch) : 'none'}"
            ></button>
          {/each}
          <label
            class="custom-color-label"
            title="Escolher outra cor"
            style="width:24px;height:24px;border-radius:9999px;border:1px dashed {rgba(p.glass_border)};background:{s.annotation_color !== null && !stagePalette.includes(s.annotation_color) ? rgb(s.annotation_color) : rgba(p.glass_elevated)}"
          >
            <input
              type="color"
              value={hexOf(s.annotation_color ?? p.accent)}
              oninput={(e) => {
                const hex = (e.currentTarget as HTMLInputElement).value.replace('#', '');
                const parsed = Number.parseInt(hex, 16);
                if (Number.isFinite(parsed)) {
                  save(() => {
                    app.settings.annotation_color = parsed;
                  });
                }
              }}
            />
          </label>
        </div>
      </div>

      <ChoiceRow
        title="Estilo do ping"
        description="Formato visual quando você clica na transmissão para chamar atenção."
        id="ping-style"
        items={pingStyles}
        selected={s.ping_style ?? 0}
        onpick={(i) =>
          save(() => {
            app.settings.ping_style = i;
          })}
      />

      <ChoiceRow
        title="Estilo do apontador laser"
        description="Aparência do feixe e do rastro ao apontar na tela."
        id="laser-style"
        items={laserStyles}
        selected={s.laser_style ?? 0}
        onpick={(i) =>
          save(() => {
            app.settings.laser_style = i;
          })}
      />

      <ChoiceRow
        title="Tamanho máximo do rastro do laser"
        description="Limite do comprimento da trilha deixada pelo apontador laser para não poluir a tela."
        id="laser-trail-length"
        items={laserTrailLengths}
        selected={s.laser_trail_length ?? 1}
        onpick={(i) =>
          save(() => {
            app.settings.laser_trail_length = i;
          })}
      />

      <ChoiceRow
        title="Tamanho dos pings e lasers"
        description="Escala visual dos efeitos no palco e na tela compartilhada."
        id="annotation-size"
        items={annotationSizes}
        selected={s.annotation_size ?? 1}
        onpick={(i) =>
          save(() => {
            app.settings.annotation_size = i;
          })}
      />

      <ChoiceRow
        title="Duração do ping"
        description="Quanto tempo cada ping permanece visível na tela."
        id="ping-duration"
        items={pingDurations}
        selected={s.ping_duration ?? 1}
        onpick={(i) =>
          save(() => {
            app.settings.ping_duration = i;
          })}
      />
    </div>
  </Card>

  <Card gap={12}>
    <ToggleRow
      title="Ambilight flutuante no palco"
      description="Projeta um halo luminoso suave com as cores reais das bordas do vídeo em volta da transmissão (fica ainda mais forte no Modo Cinema)."
      on={s.ambilight}
      toggle={() =>
        save(() => {
          app.settings.ambilight = !app.settings.ambilight;
        })}
    />
    {#if s.ambilight}
      <div style="display:grid;grid-template-columns:repeat(auto-fit, minmax(210px, 1fr));gap:14px;align-items:end">
        <div style="display:flex;flex-direction:column;gap:6px">
          <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">Modo do Ambilight</div>
          <Segmented
            items={['Vídeo dinâmico', 'Cor do tema']}
            selected={s.ambilight_mode ?? 0}
            onpick={(i) =>
              save(() => {
                app.settings.ambilight_mode = i;
              })}
          />
        </div>
        <div style="display:flex;flex-direction:column;gap:4px">
          <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">Intensidade do brilho</div>
          <SliderBar kind="AmbilightIntensity" label="{s.ambilight_intensity ?? 105}%" />
        </div>
      </div>
      <ToggleRow
        title="Espalhar cores do Ambilight atrás do vidro do app"
        description="Faz a luz de fundo do Telinha acompanhar suavemente as cores da transmissão que você está assistindo."
        on={s.ambilight_bleed}
        toggle={() =>
          save(() => {
            app.settings.ambilight_bleed = !app.settings.ambilight_bleed;
          })}
      />
    {/if}
  </Card>

  <Card gap={0}>
    <ToggleRow
      title="Mostrar reações flutuantes e combos ao vivo"
      description="Exibe emojis flutuando e o contador de combo no canto da transmissão quando a galera reage ao vivo."
      on={s.show_floating_reactions}
      toggle={() =>
        save(() => {
          app.settings.show_floating_reactions = !app.settings.show_floating_reactions;
          if (!app.settings.show_floating_reactions) {
            stage.reactions.items = {};
            stage.reactions.combos = {};
          }
        })}
    />
    <ToggleRow
      title="Ver desenhos, lasers e pings no palco"
      description="Mostra desenhos fixos, apontadores laser e pings de quem está assistindo sobre o vídeo da transmissão."
      on={s.show_stage_annotations}
      toggle={() => {
        app.settings.show_stage_annotations = !app.settings.show_stage_annotations;
        if (!app.settings.show_stage_annotations) {
          stage.pings.items = {};
          stage.laser.lasers = {};
          stage.laser.mode = null;
          stage.draw.mode = null;
        }
      }}
    />
    <ToggleRow
      title="Mostrar desenhos, lasers e pings na minha tela ao transmitir"
      description="Exibe desenhos, apontadores laser e pings dos espectadores diretamente sobre o monitor que você está compartilhando (invisível na gravação e sem bloquear seus cliques)."
      on={s.show_screen_annotations}
      toggle={() => {
        app.settings.show_screen_annotations = !app.settings.show_screen_annotations;
        if (!app.settings.show_screen_annotations) stage.screen.clearAnnotations();
        else stage.draw.syncScreen();
      }}
    />
    <ToggleRow
      title="Mostrar foto e nome de quem pingou na tela"
      description="Exibe a foto de perfil e o nome do espectador junto ao ping e ao laser (no palco e no seu monitor ao transmitir)."
      on={s.show_annotation_labels}
      toggle={() => {
        app.settings.show_annotation_labels = !app.settings.show_annotation_labels;
      }}
    />
    <ToggleRow
      title="Som ao dar ou receber ping"
      description="Toca um efeito sonoro sutil quando alguém marca um ponto na transmissão."
      on={s.ping_sound}
      toggle={() => {
        app.settings.ping_sound = !app.settings.ping_sound;
      }}
    />
  </Card>

  <div
    style="padding:16px;border-radius:{rad(14)}px;background:{withAlpha(p.accent, 0.08)};border:1px solid {withAlpha(p.accent, 0.3)};display:flex;align-items:center;gap:12px"
  >
    <div style="color:{rgb(p.accent)};display:flex"><Icon glyph={icons.INFO} size={16} /></div>
    <div style="flex:1 1 0%;min-width:0;font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}">
      Cerca de {(kbps / 1000).toFixed(1)} Mbps · aproximadamente {gbHour.toFixed(1)} GB por hora. Estes padrões abrem pré-selecionados e o app lembra sua última escolha.
    </div>
  </div>
</div>

<style>
  .auto-color-btn,
  .swatch-btn,
  .custom-color-label {
    cursor: pointer;
    transition: transform 0.12s ease, filter 0.12s ease;
  }
  .auto-color-btn:hover,
  .swatch-btn:hover,
  .custom-color-label:hover {
    transform: scale(1.08);
    filter: brightness(1.1);
  }
  .custom-color-label {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    position: relative;
    overflow: hidden;
  }
  .custom-color-label input[type='color'] {
    position: absolute;
    inset: -4px;
    width: 32px;
    height: 32px;
    opacity: 0;
    cursor: pointer;
  }
</style>
