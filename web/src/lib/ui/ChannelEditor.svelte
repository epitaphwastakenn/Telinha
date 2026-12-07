<!-- The dialog that creates a channel or edits one (`channel_editor_view`). Render it in the
     overlay layer (z-index 1260) of the window root while `groupAdmin.channel_editor`. -->
<script lang="ts">
  import { snap } from '../snap';
  let snapShift = $state('0px 0px');
  import { app } from '../state.svelte';
  import { easeOutBack, easeOutCubic } from '../anim.svelte';
  import { cleanName, CHANNEL_NAME_MAX, groupAdmin, rolesOf } from '../groupAdmin.svelte';
  import { FONT, FONT_SM, hover, rad, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import * as icons from '../icons';
  import { line } from '../icons';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import FieldInput from './group/FieldInput.svelte';
  import RoleDot from './group/RoleDot.svelte';
  import Segmented from './group/Segmented.svelte';

  const p = $derived(app.palette);
  const editor = $derived(groupAdmin.channel_editor);
  const group = $derived(editor ? groupAdmin.groupById(editor.group_id) : null);
  const roles = $derived(group ? rolesOf(group) : []);
  const original = $derived(editor?.channel_id ? group?.channels.find((c) => c.id === editor.channel_id) ?? null : null);
  const anim = $derived(editor?.anim ?? 0);
  const name = $derived(cleanName(groupAdmin.channel_name));
  const allowed = $derived(editor && editor.restricted ? editor.roles : []);
  const sameRoles = $derived(!!original && original.roles.length === allowed.length && original.roles.every((r, i) => r === allowed[i]));
  const changed = $derived(
    !!editor && name !== '' && (!original || original.name !== name || original.restricted !== editor.restricted || (editor.restricted && !sameRoles)),
  );
  const title = $derived(original ? 'Configurações do canal' : editor?.stream ? 'Criar canal de transmissão' : 'Criar canal de texto');
  const armed = $derived(editor?.delete_armed ?? false);

  function toggleRole(id: string) {
    const e = groupAdmin.channel_editor;
    if (!e) return;
    if (!e.roles.includes(id)) e.roles.push(id);
    else e.roles = e.roles.filter((r) => r !== id);
  }
</script>

{#snippet checkBox(on: boolean)}
  <div
    class="noshrink center"
    style="width:18px;height:18px;border-radius:{rad(5)}px;border:2px solid {rgb(on ? p.accent : p.muted)};{on ? `background:${rgb(p.accent)};` : ''}"
  >
    {#if on}<LineIcon name={line.CHECK} size={12} color={rgb(readableName(0xffffff, p.accent))} />{/if}
  </div>
{/snippet}

{#if editor}
  <div
    class="backdrop"
    role="presentation"
    data-group-dialog
    onmousedown={(e) => e.button === 0 && groupAdmin.closeChannelEditor()}
    style="background:{withAlpha(0, 0.45 * anim)}"
  >
    <div
      class="modal"
      use:snap={{ moves: anim, set: (t) => (snapShift = t) }}
      role="presentation"
      onmousedown={(e) => e.stopPropagation()}
      style="translate:{snapShift};transform:translate3d(0, {(1 - easeOutBack(anim)) * 16}px, 0) scale({0.965 + 0.035 * easeOutBack(anim)});padding:24px;border-radius:{rad(18)}px;background:{withAlpha(p.panel, 0.99)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};opacity:{easeOutCubic(anim)};color:{rgb(p.text)};will-change:transform,opacity"
    >
      <div style="display:flex;align-items:center;gap:12px">
        <div class="center noshrink" style="width:36px;height:36px;border-radius:{rad(10)}px;background:{hover(p)}">
          <LineIcon name={editor.stream ? line.STAGE : line.HASH} size={19} color={rgb(p.accent)} />
        </div>
        <div class="grow" style="font-size:{ts(20)}px;font-weight:700">{title}</div>
        <div
          class="close center"
          role="presentation"
          onclick={() => groupAdmin.closeChannelEditor()}
          style="width:32px;height:32px;border-radius:{rad(9)}px;color:{rgb(p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
        >
          <Icon glyph={icons.CLOSE} size={12} />
        </div>
      </div>
      <FieldInput
        bind:value={groupAdmin.channel_name}
        label="NOME DO CANAL"
        placeholder="ex.: filmes, avisos, sala 2"
        maxlength={CHANNEL_NAME_MAX}
        autofocus
        selectAll
      />
      <!-- Who talks here. -->
      <div style="display:flex;flex-direction:column;gap:8px">
        <div style="font-size:{ts(FONT_SM - 1)}px;font-weight:700;color:{rgb(p.muted)}">
          {editor.stream ? 'QUEM PODE TRANSMITIR AQUI' : 'QUEM PODE MANDAR MENSAGENS AQUI'}
        </div>
        <Segmented
          items={['Todos', 'Só alguns cargos']}
          selected={editor.restricted ? 1 : 0}
          onpick={(i) => {
            if (groupAdmin.channel_editor) groupAdmin.channel_editor.restricted = i === 1;
          }}
        />
        {#if editor.restricted}
          <div class="roles scroll-y">
            <div class="role" style="border-radius:{rad(8)}px;font-size:{ts(FONT)}px;opacity:0.75">
              {@render checkBox(true)}
              <LineIcon name={line.SHIELD} size={15} color={rgb(p.accent)} />
              <div class="grow">Dono e Admin</div>
              <div style="font-size:{ts(11)}px;color:{rgb(p.muted)}">sempre podem</div>
            </div>
            {#each roles as role (role.id)}
              {@const on = editor.roles.includes(role.id)}
              <div
                class="role pick"
                role="presentation"
                onclick={() => toggleRole(role.id)}
                style="border-radius:{rad(8)}px;font-size:{ts(FONT)}px;--hover:{hover(p)}"
              >
                {@render checkBox(on)}
                <RoleDot color={role.color} size={12} />
                <div class="grow truncate" style="min-width:0">{role.name}</div>
              </div>
            {/each}
          </div>
          {#if roles.length === 0}
            <div style="padding:12px;border-radius:{rad(10)}px;background:{withAlpha(p.accent, 0.08)};display:flex;align-items:center;gap:12px">
              <div class="grow" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}">
                Este grupo ainda não tem cargos além de Admin. Crie cargos para escolher quem mais pode falar aqui.
              </div>
              <Btn
                text="Criar cargos"
                tone="secondary"
                style="height:30px"
                onclick={() => {
                  groupAdmin.closeChannelEditor();
                  groupAdmin.openGroupSettings();
                  groupAdmin.setSettingsTab('roles');
                }}
              />
            </div>
          {/if}
        {/if}
        <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
          {#if !editor.stream && !editor.restricted}Todo mundo do grupo pode ler e mandar mensagens.
          {:else if !editor.stream}Todo mundo lê; só quem estiver marcado manda mensagens.
          {:else if !editor.restricted}Todo mundo do grupo pode assistir e compartilhar a tela.
          {:else}Todo mundo assiste; só quem estiver marcado compartilha a tela.{/if}
        </div>
      </div>
      {#if original}
        <div
          style="padding:12px;border-radius:{rad(12)}px;border:1px solid {withAlpha(p.danger, 0.4)};background:{withAlpha(p.danger, 0.06)};display:flex;align-items:center;gap:12px"
        >
          <!-- Wraps beside the button instead of pushing it out of the dialog. -->
          <div class="grow" style="min-width:0;font-size:{ts(FONT_SM)}px;color:{rgb(armed ? p.danger : p.muted)}">
            {#if armed}Tem certeza? Isso não pode ser desfeito.
            {:else if !editor.stream}Excluir o canal apaga todas as mensagens dele.
            {:else}Excluir o canal tira o palco da lista. Quem estiver transmitindo nele precisa parar antes.{/if}
          </div>
          <Btn
            glyph={icons.DELETE}
            text={armed ? 'Excluir de vez' : 'Excluir canal'}
            tone={armed ? 'danger' : 'secondary'}
            style="height:32px"
            onclick={() => groupAdmin.deleteEditedChannel()}
          />
        </div>
      {/if}
      <div style="display:flex;justify-content:flex-end;gap:8px">
        <Btn text="Cancelar" tone="secondary" onclick={() => groupAdmin.closeChannelEditor()} />
        <Btn
          glyph={icons.CHECK}
          text={original ? 'Salvar' : 'Criar canal'}
          tone="primary"
          style="opacity:{changed ? 1 : 0.4}"
          onclick={() => changed && groupAdmin.saveChannel()}
        />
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
    z-index: 1260;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .modal {
    width: 480px;
    max-width: 94%;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .close {
    cursor: pointer;
  }
  .close:hover {
    background: var(--hover);
    color: var(--text) !important;
  }
  .roles {
    max-height: 220px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .role {
    height: 38px;
    flex-shrink: 0;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .role.pick {
    cursor: pointer;
  }
  .role.pick:hover {
    background: var(--hover);
  }
</style>
