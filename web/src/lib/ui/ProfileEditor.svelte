<!-- The profile editor dialog (`profile::profile_modal`): tabs on the left, the page in the middle and, in a
     wide window, a live preview of the card beside it. Rendered inside the room layout (it covers it). -->
<script lang="ts">
  import ShellNavBack from './ShellNavBack.svelte';
  import { app } from '../state.svelte';
  import { clock, useClockWhen } from '../anim.svelte';
  import { CARD_W, PROFILE_TABS, profile, tabInfo } from '../profile.svelte';
  import { FONT_SM, FONT_MD, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import * as icons from '../icons';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import NameplateRow from './profile/NameplateRow.svelte';
  import ProfileAvatar from './profile/ProfileAvatar.svelte';
  import ProfileBannerEditor from './profile/ProfileBannerEditor.svelte';
  import ProfileCardBody from './profile/ProfileCardBody.svelte';
  import ProfileColorRow from './profile/ProfileColorRow.svelte';
  import ProfileDecorations from './profile/ProfileDecorations.svelte';
  import ProfileField from './profile/ProfileField.svelte';
  import ProfileFontPicker from './profile/ProfileFontPicker.svelte';
  import ProfileNameplates from './profile/ProfileNameplates.svelte';
  import ProfileNameStylePicker from './profile/ProfileNameStylePicker.svelte';
  import ProfilePhotoEditor from './profile/ProfilePhotoEditor.svelte';
  import ProfileSecurity from './profile/ProfileSecurity.svelte';
  import ProfileShell from './profile/ProfileShell.svelte';
  import ProfileShellBlock from './profile/ProfileShellBlock.svelte';
  import ProfileShellHeader from './profile/ProfileShellHeader.svelte';
  import ProfileShellNavItem from './profile/ProfileShellNavItem.svelte';
  import ProfileThemePicker from './profile/ProfileThemePicker.svelte';

  useClockWhen(() => app.dialogs.profileOpen || app.dialogs.profileAnim > 0.01);
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const draft = $derived(app.account.user ? profile.draft() : null);
  const tab = $derived(profile.tab);
  const info = $derived(tabInfo(tab));
  // The card preview only fits beside the editor in a wide window.
  const wide = $derived(app.layout.viewportW >= 1080);
</script>

{#snippet label(text: string)}
  <div class="noshrink" style="padding:16px 8px 6px;font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(p.muted)}">{text}</div>
{/snippet}

{#snippet rule()}
  <div class="noshrink" style="height:1px;background:{rgba(p.glass_border)}"></div>
{/snippet}

{#snippet section(text: string, top = 0)}
  <div class="noshrink" style="margin-top:{top}px;font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(p.muted)}">{text}</div>
{/snippet}

{#if app.dialogs.profileAnim > 0.01 && draft}
  <ProfileShell anim={app.dialogs.profileAnim} onclose={() => profile.closeProfile()}>
    {#snippet nav()}
      <ShellNavBack onclick={() => profile.closeProfile()} />
      <!-- `shell::nav_header`: who is being configured. -->
      <div class="noshrink" style="margin-bottom:8px;padding:8px;display:flex;align-items:center;gap:10px;border-radius:{rad(10)}px">
        <ProfileAvatar src={profile.avatarPreview} size={40} t={0} />
        <div style="flex:1 1 0%;min-width:0">
          <div class="truncate" style="font-size:{ts(13 + 1)}px;font-weight:600">{draft.display_name}</div>
          <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">@{draft.username}</div>
        </div>
      </div>
      {@render label('Perfil')}
      {#each PROFILE_TABS as id (id)}
        {#if id === 'Security'}{@render label('Conta')}{/if}
        {@const [glyph, name] = tabInfo(id)}
        <ProfileShellNavItem {glyph} label={name} on={tab === id} onclick={() => profile.openTab(id)} />
      {/each}
    {/snippet}

    <div class="rel col shell-page" style="flex:1 1 0%;min-width:0;height:100%">
      <ProfileShellHeader title={info[1]} description={info[2]} onclose={() => profile.closeProfile()} />
      <div class="shell-columns" style="flex:1 1 0%;min-height:0;padding:0 36px;display:flex;gap:28px">
        {#key tab}
          <!-- Scrolls on its own, per page. -->
          <div class="scroll-y view-enter" style="flex:1 1 0%;min-width:0;height:100%;padding:8px 8px 24px 0">
            <div class="col" style="gap:24px">
              {#if tab === 'Identity'}
                <div class="noshrink">
                  <ProfileField
                    field="ProfileName"
                    bind:value={profile.name}
                    label="Nome de exibição"
                    placeholder="Nome de exibição"
                    glyph={icons.PERSON}
                    emoji
                    max={32}
                  />
                </div>
                <ProfileShellBlock title="Fonte do nome" description="Como seu nome aparece nos chats e no cartão.">
                  <ProfileFontPicker />
                </ProfileShellBlock>
                {@render rule()}
                <ProfileShellBlock title="Estilo do nome" description="Um degradê ou um brilho por cima do nome. O degradê toma o lugar da cor.">
                  <ProfileNameStylePicker />
                </ProfileShellBlock>
                {@render rule()}
                <ProfileShellBlock title="Cor do nome" description="Ela se ajusta para continuar legível no tema de quem vê.">
                  <ProfileColorRow />
                </ProfileShellBlock>
                {@render rule()}
                <div class="noshrink">
                  <ProfileField
                    field="ProfileBio"
                    bind:value={profile.bio}
                    label="Sobre mim"
                    placeholder="Conte um pouco sobre você"
                    emoji
                    max={190}
                    multiline
                  />
                </div>
              {:else if tab === 'Avatar'}
                <ProfileShellBlock title="Foto do perfil">
                  <ProfilePhotoEditor />
                </ProfileShellBlock>
                {@render rule()}
                <ProfileShellBlock title="Borda do avatar" description="Um enfeite animado em volta da sua foto.">
                  <ProfileDecorations />
                </ProfileShellBlock>
              {:else if tab === 'Banner'}
                <ProfileBannerEditor />
              {:else if tab === 'Theme'}
                <ProfileThemePicker />
              {:else if tab === 'Nameplate'}
                <ProfileNameplates />
              {:else}
                <ProfileSecurity />
              {/if}
              {#if profile.error}
                <!-- `widgets::banner` -->
                <div
                  style="padding:8px 12px;border-radius:{rad(12)}px;display:flex;align-items:center;gap:8px;background:{withAlpha(p.accent, 0.1)};border:1px solid {withAlpha(p.accent, 0.45)}"
                >
                  <div style="color:{rgb(p.accent)}"><Icon glyph={icons.INFO} size={14} /></div>
                  <div style="flex:1 1 0%;font-size:{ts(FONT_MD - 1)}px;color:{rgb(p.text)}">{profile.error}</div>
                </div>
              {/if}
            </div>
          </div>
        {/key}
        {#if wide}
          <div class="scroll-y col noshrink" style="width:{CARD_W}px;height:100%;padding:8px 0 24px;gap:8px">
            {@render section('Prévia')}
            <div class="noshrink"><ProfileCardBody info={draft} viewer={p} {t} /></div>
            {@render section('Nas listas', 8)}
            <NameplateRow id={profile.nameplate} {draft} {p} {t} />
            <div class="noshrink" style="font-size:{ts(FONT_SM - 0.5)}px;color:{rgb(p.muted)}">
              É assim que as pessoas veem seu perfil ao clicar em você.
            </div>
          </div>
        {/if}
      </div>
      <div
        class="noshrink"
        style="padding:12px 36px;display:flex;align-items:center;gap:8px;background:{withAlpha(p.base, 0.35)};border-top:1px solid {rgba(p.glass_border)}"
      >
        <div class="truncate" style="flex:1 1 0%;min-width:0;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
          As mudanças aparecem para todos depois de salvar.
        </div>
        <Btn text="Cancelar" tone="ghost" style="width:110px" onclick={() => profile.closeProfile()} />
        {#if app.account.loading}
          <Btn tone="primary" style="width:130px"><LoadingDots color={0xffffff} /></Btn>
        {:else}
          <Btn glyph={icons.CHECK} text="Salvar perfil" tone="primary" style="width:130px" onclick={() => profile.save()} />
        {/if}
      </div>
    </div>
  </ProfileShell>
{/if}
