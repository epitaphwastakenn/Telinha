<!-- The invite dialog, like Discord's "Convidar amigos" (`invite.rs`): the group's code in a big
     field with its copy button, how many people it lets in, and how long it lasts. Codes
     come from the server and work for 24 hours. Render it in the overlay layer (z-index
     1100) of the window root; it shows while `app.invite_anim > 0.01`. -->
<script lang="ts">
  import { snap } from '../snap';
  let snapShift = $state('0px 0px');
  import { onMount } from 'svelte';
  import { app } from '../state.svelte';
  import { serverHost } from '../server';
  import { clock, easeOutBack, easeOutCubic, progress } from '../anim.svelte';
  import { COPIED_SECONDS, GROUP_MAX, groupAdmin, SWAP_SECONDS, usesLabel, validity } from '../groupAdmin.svelte';
  import { FONT, FONT_SM, hover, hoverBorder, mix, motionSpeed, rad, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss, glowCss, gradient } from '../style';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import GroupAvatar from './group/GroupAvatar.svelte';

  const GLASS_BLUR = 30;
  const SCRIM_BLUR = 7;

  const p = $derived(app.palette);
  // Codes count down their day: look again every second while the dialog is up.
  let now = $state(performance.now());
  onMount(() => {
    const id = setInterval(() => (now = performance.now()), 1000);
    return () => clearInterval(id);
  });

  const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

  /** How far the copy button is into "Copiado!": past 1 as it lands, back to 0 once read. */
  function copiedLevel(copied: number | null, motion: number | null): number {
    if (copied == null) return 0;
    const held = COPIED_SECONDS * 1000;
    if (performance.now() - copied < held) return easeOutBack(progress(copied, SWAP_SECONDS, motion));
    return 1 - easeOutCubic(progress(copied + held, SWAP_SECONDS, motion));
  }

  const v = $derived.by(() => {
    void clock.frame;
    void now;
    const anim = app.invite_anim;
    const open = app.invite_menu_open;
    const motion = motionSpeed(app.settings);
    const group = app.selected;
    const name = group?.name ?? '';
    const groupId = group?.id ?? '';
    const iconVersion = group?.icon_version ?? 0;
    const members = group?.members.length ?? 0;
    const remaining = Math.max(GROUP_MAX - members, 1);
    const full = members >= GROUP_MAX;
    const uses = Math.min(Math.max(groupAdmin.invite_uses, 1), remaining);
    const asked = groupAdmin.invite_asked;
    const busy = !!asked && asked.group === groupId;
    const made = groupAdmin.invite_made_at;
    const age = made ? (performance.now() - made.at) / 1000 : 0;
    const expired = groupAdmin.invite_code != null && !!made && validity(age) == null;
    const hasCode = groupAdmin.invite_code != null && !expired;
    // Making a new one, the field says so instead of showing the old code.
    const code = hasCode && !busy ? groupAdmin.invite_code : null;
    const madeUses = made?.uses ?? uses;
    // The limit changed since the code was made: only a new code takes it.
    const stale = code != null && madeUses !== uses;

    const shown = open ? easeOutBack(anim) : anim;
    const level = copiedLevel(groupAdmin.invite_copied, motion);
    const lit = clamp01(level);
    const [reveal, sweep] =
      made && code != null ? [easeOutCubic(progress(made.at, 0.28, motion)), progress(made.at, 0.6, motion)] : [1, 1];
    const stepped = groupAdmin.invite_stepped;
    const [rolled, way] = stepped ? [easeOutCubic(progress(stepped.at, 0.18, motion)), stepped.way] : [1, 0];

    let hint: string, hintColor: number;
    if (full && code == null) [hint, hintColor] = ['O grupo já tem 25 integrantes, o máximo.', p.danger];
    else if (code != null && made) [hint, hintColor] = [`${validity(age) ?? ''} · ${usesLabel(made.uses)}`, p.muted];
    else [hint, hintColor] = [`O link vai valer por 24 horas · ${usesLabel(uses)}`, p.muted];

    return {
      anim, open, name, groupId, iconVersion, members, remaining, full, uses, busy, expired, hasCode, code, stale, shown,
      level, lit, reveal, sweep, rolled, way, hint, hintColor,
    };
  });

  const onAccent = $derived(readableName(0xffffff, p.accent));
  const onGreen = $derived(readableName(0xffffff, p.green));

  /** Opening, the parts follow one another in; closing, they leave together. */
  function part(i: number): number {
    if (!v.open) return 1;
    const delay = i * 0.1;
    return easeOutCubic(clamp01((v.anim - delay) / (1 - delay)));
  }
  function enter(i: number): string {
    const t = part(i);
    return `position:relative;opacity:${t};transform:translate3d(0,${(1 - t) * 8}px,0);`;
  }
</script>

{#snippet label(text: string, glyph: string, color: number, top: number, opacity: number)}
  <div
    style="position:absolute;left:0;right:0;top:0;transform:translate3d(0,{top}px,0);height:100%;display:flex;align-items:center;justify-content:center;gap:7px;font-weight:600;color:{rgb(color)};opacity:{opacity}"
  >
    <LineIcon name={glyph} size={15} color={rgb(color)} />
    {text}
  </div>
{/snippet}

{#snippet step(disabled: boolean, glyph: string, by: number)}
  <div
    class="step"
    class:enabled={!disabled}
    role="presentation"
    onclick={() => groupAdmin.stepInviteUses(by, v.remaining)}
    style="opacity:{disabled ? 0.35 : 1};--hover:{hover(p)};--accent:{rgb(p.accent)};color:{rgb(p.text)}"
  >
    <Icon {glyph} size={10} />
  </div>
{/snippet}

{#if app.invite_anim > 0.01 && app.selected}
  <div
    class="backdrop"
    role="presentation"
    data-group-dialog
    style="background:{withAlpha(0, 0.36 * v.anim)};pointer-events:{v.open ? 'auto' : 'none'}"
    onmousedown={(e) => v.open && e.button === 0 && (app.invite_menu_open = false)}
  >
    <div class="inset0" style="opacity:{easeOutCubic(v.anim)};backdrop-filter:blur({SCRIM_BLUR * 0.55}px);-webkit-backdrop-filter:blur({SCRIM_BLUR * 0.55}px);pointer-events:none"></div>
    <div class="slot" role="presentation" onmousedown={(e) => e.stopPropagation()} style="transform:translate3d(0, {(1 - v.shown) * 18}px, 0) scale({0.965 + 0.035 * v.shown});will-change:transform">
      <div
        class="abs"
        style="inset:1px;border-radius:{rad(18) - 1}px;opacity:{easeOutCubic(v.anim)};backdrop-filter:blur({GLASS_BLUR * 0.55}px);-webkit-backdrop-filter:blur({GLASS_BLUR * 0.55}px);pointer-events:none"
      ></div>
      <div
        class="dialog"
        use:snap={{ moves: v.anim, set: (t) => (snapShift = t) }}
        style="translate:{snapShift};border-radius:{rad(18)}px;background:{withAlpha(p.panel, 0.74)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.3)};opacity:{easeOutCubic(v.anim)};color:{rgb(p.text)}"
      >
        <!-- The accent glowing faintly behind the header. -->
        <div
          class="abs"
          style="top:0;left:0;right:0;height:130px;border-top-left-radius:{rad(18)}px;border-top-right-radius:{rad(18)}px;background:{gradient(180, withAlpha(p.accent, 0.16), 0, withAlpha(p.accent, 0), 1)}"
        ></div>
        <!-- Header. -->
        <div style="{enter(0)}flex-shrink:0;padding:20px 20px 16px;display:flex;align-items:center;gap:14px">
          <div class="rel noshrink">
            <GroupAvatar name={v.name} id={v.groupId} version={v.iconVersion} size={48} />
            <div
              class="abs center"
              style="right:-6px;bottom:-6px;width:24px;height:24px;border-radius:9999px;background:{rgb(p.accent)};border:2px solid {rgb(p.panel)};box-shadow:{glowCss(p.accent, 0.35, 10)}"
            >
              <LineIcon name={line.USER_PLUS} size={12} color={rgb(onAccent)} />
            </div>
          </div>
          <div class="grow" style="min-width:0">
            <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Convidar amigos para</div>
            <div class="truncate" style="font-size:{ts(19)}px;font-weight:700">{v.name}</div>
          </div>
          <div
            class="close center"
            role="presentation"
            use:tip={{ text: 'Fechar', keys: 'Esc' }}
            onclick={() => (app.invite_menu_open = false)}
            style="--hover:{hover(p)}"
          >
            <LineIcon name={line.X} size={17} color={rgb(p.muted)} />
          </div>
        </div>
        <!-- Body. -->
        <div style="padding:0 20px 20px;display:flex;flex-direction:column;gap:10px">
          <div style="{enter(1)}display:flex;align-items:center;padding:0 4px;font-size:{ts(10.5)}px;font-weight:700;color:{rgb(p.muted)}">
            <div class="grow">LINK DE CONVITE</div>
            {v.members}/{GROUP_MAX} INTEGRANTES
          </div>
          <div style={enter(1)}>
            <!-- The code's field: the code (or what is going on) and the main action. -->
            <div
              class="field"
              class:copy={v.code != null}
              role="presentation"
              use:tip={v.code != null ? 'Clique para copiar' : null}
              onclick={() => v.code != null && groupAdmin.copyInvite()}
              style="border-radius:{rad(13)}px;background:{withAlpha(p.base, 0.5)};border:1px solid {rgba(p.glass_border)};--hover:{hoverBorder(p)}"
            >
              <!-- A sheen crosses the field as a new code lands in it. -->
              {#if v.sweep < 1}
                <div
                  class="abs"
                  style="top:0;bottom:0;left:{(-0.25 + easeOutCubic(v.sweep) * 1.45) * 100}%;width:96px;display:flex;opacity:{clamp01(Math.min(1 - v.sweep, v.sweep * 4))}"
                >
                  <div style="width:48px;height:100%;background:{gradient(90, withAlpha(p.accent, 0), 0, withAlpha(p.accent, 0.24), 1)}"></div>
                  <div style="width:48px;height:100%;background:{gradient(90, withAlpha(p.accent, 0.24), 0, withAlpha(p.accent, 0), 1)}"></div>
                </div>
              {/if}
              <!-- Ringed in green while the button says "Copiado!". -->
              {#if v.lit > 0.001}
                <div
                  class="abs"
                  style="inset:0;border-radius:{rad(13)}px;border:1px solid {rgb(p.green)};background:{withAlpha(p.green, 0.06)};opacity:{v.lit}"
                ></div>
              {/if}
              <div class="rel noshrink" style="display:flex">
                <LineIcon name={line.LINK} size={17} color={rgb(v.code != null ? p.accent : p.muted)} />
              </div>
              <div class="grow rel" style="min-width:0">
                {#if v.busy}
                  <div style="font-size:{ts(FONT + 0.5)}px;color:{rgb(p.muted)}">Gerando um link…</div>
                {:else if v.code != null}
                  <div
                    class="truncate"
                    style="position:relative;left:{(1 - v.reveal) * -12}px;opacity:{v.reveal};font-family:Consolas;font-size:{ts(13)}px;font-weight:600;color:{rgb(p.text)}"
                  >
                    {serverHost(groupAdmin.inviteLink() ?? v.code)}
                  </div>
                {:else}
                  <div class="truncate" style="font-size:{ts(FONT + 0.5)}px;color:{rgb(p.muted)}">
                    {v.expired ? 'Este link expirou' : v.full ? 'O grupo está cheio' : 'Nenhum link ainda'}
                  </div>
                {/if}
              </div>
              <div class="rel noshrink">
                {#if v.busy}
                  <Btn tone="primary" style="width:132px;opacity:0.75">
                    <LoadingDots color={onAccent} />
                  </Btn>
                {:else if v.code != null}
                  <Btn
                    tone="primary"
                    style="width:118px;{v.lit > 0.001 ? `--shadow:${glowCss(mix(p.accent, p.green, v.lit), 0.32, 14)};` : ''}"
                    onclick={(e) => {
                      e.stopPropagation();
                      groupAdmin.copyInvite();
                    }}
                  >
                    <div
                      style="position:absolute;inset:0;opacity:{v.lit};background:{gradient(180, rgb(mix(p.green, 0xffffff, 0.12)), 0, rgb(p.green), 1)}"
                    ></div>
                    {@render label('Copiar', line.COPY, onAccent, -18 * v.level, 1 - v.lit)}
                    {@render label('Copiado!', line.CHECK, onGreen, 18 * (1 - v.level), v.lit)}
                  </Btn>
                {:else}
                  <Btn
                    glyph={icons.LINK}
                    text="Gerar link"
                    tone="primary"
                    style="width:132px;{v.full ? 'opacity:0.45;' : ''}"
                    onclick={(e) => {
                      if (v.full) return;
                      e.stopPropagation();
                      groupAdmin.generateInvite();
                    }}
                  />
                {/if}
              </div>
            </div>
          </div>
          <div
            style="{enter(2)}display:flex;align-items:center;gap:6px;padding:0 4px;font-size:{ts(FONT_SM)}px;color:{rgb(v.hintColor)}"
          >
            <LineIcon name={line.CLOCK} size={13} color={rgb(v.hintColor)} />
            <div class="grow truncate" style="min-width:0">{v.hint}</div>
          </div>
          <div style="{enter(3)}margin-top:6px">
            <!-- Max uses: a compact stepper whose number rolls the way it went. -->
            <div
              style="padding:12px;display:flex;align-items:center;gap:12px;border-radius:{rad(13)}px;background:{rgba(p.glass_elevated)};border:1px solid {v.stale ? withAlpha(p.accent, 0.45) : rgba(p.glass_border)}"
            >
              <div class="noshrink center" style="width:34px;height:34px;border-radius:{rad(10)}px;background:{hover(p)}">
                <LineIcon name={line.USERS} size={17} color={rgb(p.accent)} />
              </div>
              <div class="grow" style="min-width:0">
                <div style="font-size:{ts(FONT + 0.5)}px;font-weight:600">Máximo de usos</div>
                <div class="truncate" style="font-size:{ts(FONT_SM - 0.5)}px;color:{rgb(v.stale ? p.accent : p.muted)}">
                  {v.stale
                    ? 'Gere um novo link para aplicar'
                    : v.uses === 1
                      ? 'Só 1 pessoa pode entrar com ele'
                      : `Até ${v.uses} pessoas podem entrar com ele`}
                </div>
              </div>
              <div
                class="noshrink"
                style="height:36px;padding:0 4px;display:flex;align-items:center;border-radius:9999px;background:{withAlpha(p.base, 0.45)};border:1px solid {rgba(p.glass_border)}"
              >
                {@render step(!(v.uses > 1), '\u{E738}', -1)}
                <div style="width:32px;height:28px;overflow:hidden;display:flex;align-items:center;justify-content:center">
                  <div style="position:relative;top:{(1 - v.rolled) * 12 * v.way}px;opacity:{0.3 + 0.7 * v.rolled};font-size:{ts(16)}px;font-weight:700">
                    {v.uses}
                  </div>
                </div>
                {@render step(!(v.uses < v.remaining), icons.ADD, 1)}
              </div>
            </div>
          </div>
        </div>
        <!-- Footer. -->
        <div
          style="{enter(4)}flex-shrink:0;padding:12px 20px;display:flex;align-items:center;gap:12px;border-top:1px solid {rgba(p.glass_border)};background:{withAlpha(p.base, 0.22)}"
        >
          <div class="grow" style="min-width:0;font-size:{ts(FONT_SM - 0.5)}px;color:{rgb(p.muted)}">
            Quem é novo cola o link ao abrir o Telinha.
          </div>
          {#if v.hasCode}
            <Btn
              glyph={icons.REFRESH}
              text="Gerar novo link"
              tone={v.stale ? 'primary' : 'secondary'}
              style="height:32px;padding:0 12px;{v.busy || v.full ? 'opacity:0.45;' : ''}"
              onclick={() => {
                if (!v.busy && !v.full) groupAdmin.generateInvite();
              }}
            />
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: absolute;
    top: 40px;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 1100;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .slot {
    position: relative;
    flex-shrink: 0;
    width: 460px;
    max-width: 94%;
  }
  .dialog {
    position: relative;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .close {
    flex-shrink: 0;
    width: 32px;
    height: 32px;
    border-radius: 9999px;
    cursor: pointer;
  }
  .close:hover {
    background: var(--hover);
  }
  .close:active {
    opacity: 0.7;
  }
  .field {
    position: relative;
    overflow: hidden;
    height: 54px;
    padding: 0 9px 0 14px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .field.copy {
    cursor: pointer;
  }
  .field.copy:hover {
    border-color: var(--hover) !important;
  }
  .step {
    width: 28px;
    height: 28px;
    border-radius: 9999px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .step.enabled {
    cursor: pointer;
  }
  .step.enabled:hover {
    background: var(--hover);
    color: var(--accent) !important;
  }
  .step.enabled:active {
    opacity: 0.7 !important;
  }
</style>
