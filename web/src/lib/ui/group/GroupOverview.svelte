<!-- "Visão geral" of group settings (`group_overview`): icon, name and, for the owner,
     deleting the group. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { groupAdmin, cleanName } from '../../groupAdmin.svelte';
  import { FONT_SM, rad, rgb, ts, withAlpha } from '../../theme';
  import * as icons from '../../icons';
  import Btn from '../Btn.svelte';
  import FieldInput from './FieldInput.svelte';
  import GroupAvatar from './GroupAvatar.svelte';
  import ShellBlock from './ShellBlock.svelte';
  import ShellRule from './ShellRule.svelte';

  const p = $derived(app.palette);
  const group = $derived(app.selected!);
  const isOwner = $derived(groupAdmin.isOwner());
  const renamed = $derived(cleanName(groupAdmin.group_rename));
  const canRename = $derived(renamed !== '' && renamed !== group.name);
  const confirm = $derived(groupAdmin.group_delete_confirm);
</script>

<div style="display:flex;flex-direction:column;gap:24px">
  <ShellBlock title="Ícone" description="PNG, JPG ou WebP. A imagem é cortada em quadrado.">
    <div style="display:flex;align-items:center;gap:16px">
      <GroupAvatar name={group.name} id={group.id} version={group.icon_version} size={88} />
      <Btn glyph={icons.UPLOAD} text="Enviar ícone" tone="secondary" onclick={() => groupAdmin.chooseGroupIcon()} />
    </div>
  </ShellBlock>
  <ShellRule />
  <ShellBlock title="Nome" description="Aparece na barra de grupos e nos convites.">
    <div style="display:flex;align-items:flex-end;gap:8px">
      <div class="grow" style="min-width:0">
        <FieldInput
          bind:value={groupAdmin.group_rename}
          placeholder="Nome do grupo"
          maxlength={50}
          autofocus
          focusTick={groupAdmin.focus_rename}
        />
      </div>
      <Btn
        glyph={icons.CHECK}
        text="Salvar"
        tone="primary"
        style="height:38px;opacity:{canRename ? 1 : 0.4}"
        onclick={() => canRename && groupAdmin.renameSelectedGroup()}
      />
    </div>
  </ShellBlock>
  {#if isOwner}
    <ShellRule />
    <div
      style="flex-shrink:0;padding:16px;border-radius:{rad(12)}px;border:1px solid {withAlpha(p.danger, 0.4)};background:{withAlpha(p.danger, 0.06)};display:flex;align-items:center;gap:12px"
    >
      <div class="grow" style="min-width:0">
        <div style="font-weight:600;color:{rgb(p.danger)}">Excluir grupo</div>
        <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
          {confirm ? 'Tem certeza? Todos perdem o acesso e isso não pode ser desfeito.' : 'Remove o grupo para todos os integrantes.'}
        </div>
      </div>
      <Btn
        glyph={icons.DELETE}
        text={confirm ? 'Excluir definitivamente' : 'Excluir'}
        tone={confirm ? 'danger' : 'secondary'}
        onclick={() => {
          if (groupAdmin.group_delete_confirm) groupAdmin.deleteSelectedGroup();
          else groupAdmin.group_delete_confirm = true;
        }}
      />
    </div>
  {/if}
</div>
