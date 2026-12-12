<!-- Group settings (`group_settings.rs`): icon, name and (for the owner) deleting the group,
     plus the group's roles, in the big dialog's frame. Render it in the overlay layer
     (z-index 1250) of the window root while `app.dialogs.groupSettingsOpen`. -->
<script lang="ts">
  import ShellNavBack from './ShellNavBack.svelte';
  import { app } from '../state.svelte';
  import { groupAdmin, type SettingsTab } from '../groupAdmin.svelte';
  import * as icons from '../icons';
  import GroupAvatar from './group/GroupAvatar.svelte';
  import GroupOverview from './group/GroupOverview.svelte';
  import GroupShell from './group/GroupShell.svelte';
  import RolesTab from './group/RolesTab.svelte';
  import ShellNav from './group/ShellNav.svelte';
  import ShellNavHeader from './group/ShellNavHeader.svelte';
  import ShellNavItem from './group/ShellNavItem.svelte';
  import ShellNavLabel from './group/ShellNavLabel.svelte';
  import ShellPageHeader from './group/ShellPageHeader.svelte';

  const group = $derived(app.rooms.selected);
  const tab = $derived(groupAdmin.group_settings_tab);
  const members = $derived(group?.members.length ?? 0);
  const tabs: [SettingsTab, string, string][] = [
    ['overview', icons.SETTINGS, 'Visão geral'],
    ['roles', icons.PEOPLE, 'Cargos'],
  ];
  const [title, description] = $derived(
    tab === 'overview' ? ['Visão geral', 'Ícone e nome do grupo.'] : ['Cargos', 'Crie cargos e escolha quem fala em cada canal.'],
  );
</script>

{#if app.dialogs.groupSettingsAnim > 0.01 && group}
  <GroupShell anim={app.dialogs.groupSettingsAnim} open={app.dialogs.groupSettingsOpen} onclose={() => groupAdmin.closeGroupSettings()}>
    <ShellNav watch={tab}>
      <ShellNavBack onclick={() => groupAdmin.closeGroupSettings()} />
      <ShellNavHeader title={group.name} subtitle={members === 1 ? '1 integrante' : `${members} integrantes`}>
        {#snippet picture()}
          <GroupAvatar name={group.name} id={group.id} version={group.icon_version} size={40} />
        {/snippet}
      </ShellNavHeader>
      <ShellNavLabel label="Grupo" />
      {#each tabs as [id, glyph, name] (id)}
        <ShellNavItem {glyph} label={name} on={tab === id} onclick={() => groupAdmin.setSettingsTab(id)} />
      {/each}
    </ShellNav>
    <div class="grow shell-page" style="min-width:0;height:100%;display:flex;flex-direction:column">
      <ShellPageHeader {title} {description} onclose={() => groupAdmin.closeGroupSettings()} />
      <div class="grow scroll-y shell-body" style="padding:8px 36px 36px">
        {#key tab}
          <div class="view-enter">
            {#if tab === 'overview'}
              <GroupOverview />
            {:else}
              <RolesTab />
            {/if}
          </div>
        {/key}
      </div>
    </div>
  </GroupShell>
{/if}
