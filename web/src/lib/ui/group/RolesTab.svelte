<!-- "Cargos" tab of the group settings (`roles_tab`): the built-in Admin, the group's roles
     and the form that creates or edits one. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { cleanName, groupAdmin, rolesOf, ROLE_COLORS, ROLE_NAME_MAX } from '../../groupAdmin.svelte';
  import { FONT_SM, hover, rad, readableName, rgb, rgba, ts, withAlpha } from '../../theme';
  import * as icons from '../../icons';
  import { line } from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import Btn from '../Btn.svelte';
  import LineIcon from '../LineIcon.svelte';
  import FieldInput from './FieldInput.svelte';
  import RoleDot from './RoleDot.svelte';

  const p = $derived(app.palette);
  const group = $derived(app.rooms.selected!);
  const admins = $derived(group.members.filter((m) => m.role === 'admin').length);
  const people = (n: number) => (n === 0 ? 'ninguém' : n === 1 ? '1 pessoa' : `${n} pessoas`);
  const editor = $derived(groupAdmin.role_editor);
  const editing = $derived(editor.editing != null);
  const name = $derived(cleanName(groupAdmin.role_name));
  const color = $derived(editor.color);
</script>

{#snippet swatch(id: string, value: number | null, tipText?: string)}
  {@const on = color === value}
  <div
    class="swatch"
    role="presentation"
    use:tip={tipText ?? null}
    onclick={() => (groupAdmin.role_editor.color = value)}
    style="border:2px solid {on ? rgb(p.text) : 'transparent'}"
  >
    <RoleDot color={value} size={18} />
  </div>
{/snippet}

<div style="display:flex;flex-direction:column;gap:16px">
  <div class="list scroll-y">
    <div class="row" style="border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)}">
      <LineIcon name={line.SHIELD} size={18} color={rgb(p.accent)} />
      <div class="grow" style="min-width:0">
        <div style="display:flex;align-items:center;gap:8px">
          <div style="font-weight:600">Admin</div>
          <div style="padding:0 6px;border-radius:{rad(4)}px;background:{withAlpha(p.accent, 0.14)};font-size:{ts(10)}px;font-weight:600;color:{rgb(p.accent)}">
            Cargo base
          </div>
        </div>
        <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
          Gerencia o grupo, os canais e os cargos. Fala e transmite em qualquer canal.
        </div>
      </div>
      <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{people(admins)}</div>
    </div>
    {#each rolesOf(group) as role (role.id)}
      {@const count = group.members.filter((m) => m.roles.includes(role.id)).length}
      {@const isEditing = editor.editing === role.id}
      {@const armed = editor.delete_armed === role.id}
      <div
        class="row"
        style="border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {isEditing ? withAlpha(p.accent, 0.6) : rgba(p.glass_border)}"
      >
        <RoleDot color={role.color} size={14} />
        <div class="grow" style="min-width:0">
          <div class="truncate" style="font-weight:600;color:{rgb(role.color != null ? readableName(role.color, p.panel) : p.text)}">{role.name}</div>
          <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{people(count)}</div>
        </div>
        <div
          class="action"
          role="presentation"
          use:tip={'Editar'}
          onclick={() => groupAdmin.editRole(role.id)}
          style="border-radius:{rad(7)}px;--hover:{hover(p)}"
        >
          <LineIcon name={line.PENCIL} size={15} color={rgb(p.muted)} />
        </div>
        <div
          class="action"
          role="presentation"
          use:tip={armed ? 'Clique de novo para excluir' : 'Excluir cargo'}
          onclick={() => groupAdmin.deleteRole(role.id)}
          style="border-radius:{rad(7)}px;--hover:{hover(p)};--armed:{armed ? withAlpha(p.danger, 0.2) : 'transparent'}"
        >
          <LineIcon name={line.TRASH} size={15} color={rgb(p.danger)} />
        </div>
      </div>
    {/each}
  </div>
  <div
    style="padding:16px;border-radius:{rad(12)}px;background:{withAlpha(p.base, 0.35)};border:1px solid {rgba(p.glass_border)};display:flex;flex-direction:column;gap:12px"
  >
    <div style="font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(p.muted)}">{editing ? 'Editar cargo' : 'Novo cargo'}</div>
    <FieldInput
      bind:value={groupAdmin.role_name}
      placeholder="Nome do cargo, ex.: Moderação"
      maxlength={ROLE_NAME_MAX}
      autofocus
      focusTick={groupAdmin.focus_role}
    />
    <div style="display:flex;flex-wrap:wrap;gap:6px">
      {@render swatch('role-color-none', null, 'Sem cor')}
      {#each ROLE_COLORS as value (value)}
        {@render swatch(`role-color-${value}`, value)}
      {/each}
    </div>
    <div style="display:flex;align-items:center;gap:8px">
      <div class="grow" style="display:flex;align-items:center;gap:8px;min-width:0">
        {#if name}
          <RoleDot {color} size={10} />
          <div class="truncate" style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(color != null ? readableName(color, p.panel) : p.text)}">{name}</div>
        {/if}
      </div>
      {#if editing}
        <Btn text="Cancelar" tone="secondary" style="height:32px" onclick={() => groupAdmin.cancelRoleEdit()} />
      {/if}
      <Btn
        glyph={editing ? icons.CHECK : icons.ADD}
        text={editing ? 'Salvar' : 'Criar cargo'}
        tone="primary"
        style="height:32px;opacity:{name ? 1 : 0.4}"
        onclick={() => name && groupAdmin.saveRole()}
      />
    </div>
  </div>
  <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
    Para dar um cargo a alguém, {app.layout.mobile ? 'segure o dedo' : 'clique com o botão direito'} na pessoa em Pessoas. Para escolher quem fala em um canal, use a engrenagem ao lado do nome dele.
  </div>
</div>

<style>
  .list {
    max-height: 380px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row {
    min-height: 50px;
    flex-shrink: 0;
    padding: 8px 12px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .action {
    width: 30px;
    height: 30px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .action {
    background: var(--armed, transparent);
  }
  .action:hover {
    background: var(--hover);
  }
  .swatch {
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    border-radius: 9999px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
