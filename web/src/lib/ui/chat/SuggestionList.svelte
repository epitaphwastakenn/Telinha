<script lang="ts">
  import { app } from '../../state.svelte';
  import { active, FONT, FONT_SM, hover, rad, rgb, rgba, ts } from '../../theme';
  import { elevationCss } from '../../style';
  import { nameStyle } from '../../fonts';
  import type { Person } from '../../chatText';
  import { code as emojiCode, type Emoji } from '../../emoji';
  import type { SlashCommand } from '../../slash';
  import DecoratedAvatar from '../DecoratedAvatar.svelte';
  import { chatScope } from './scope.svelte';

  interface Props {
    commands: SlashCommand[];
    people: Person[];
    shortcodes: Emoji[];
    chosen: number;
    raised: number;
    completeCommand: (command: SlashCommand) => void;
    completeMention: (person: Person) => void;
    completeShortcode: (glyph: string) => void;
  }

  let { commands, people, shortcodes, chosen, raised, completeCommand, completeMention, completeShortcode }: Props = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
</script>

{#if commands.length > 0}
  <div class="suggest" role="presentation" onpointerdown={(e) => e.preventDefault()} style="bottom:{58 + raised}px;border-radius:{rad(10)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.8)}">
    <div class="suggest-title" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{app.layout.mobile ? 'Comandos · toque para escolher' : 'Comandos · Tab ou Enter para escolher'}</div>
    {#each commands as command, i (command.name)}
      <div
        class="suggest-row"
        role="presentation"
        onclick={(e) => {
          e.stopPropagation();
          completeCommand(command);
        }}
        style="height:34px;border-radius:{rad(6)}px;--hover:{hover(p)};{i === chosen ? `background:${active(p)}` : ''}"
      >
        <div class="noshrink" style="font-size:{ts(FONT)}px;font-weight:600;color:{rgb(p.text)}">/{command.name}</div>
        <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{command.hint}</div>
      </div>
    {/each}
  </div>
{:else if people.length > 0}
  <!-- Like Discord's list above the composer (`mention_list`); a tap picks on a phone. -->
  <div class="suggest" role="presentation" onpointerdown={(e) => e.preventDefault()} style="bottom:{58 + raised}px;border-radius:{rad(10)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.8)}">
    <div class="suggest-title" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
      {app.layout.mobile ? 'Membros · toque para mencionar' : 'Membros · Tab ou Enter para mencionar'}
    </div>
    {#each people as person, i (person.id)}
      {@const look = scope.personLook(person.id, null)}
      <div
        class="suggest-row"
        role="presentation"
        onclick={(e) => {
          e.stopPropagation();
          completeMention(person);
        }}
        style="height:38px;border-radius:{rad(6)}px;--hover:{hover(p)};{i === chosen ? `background:${active(p)}` : ''}"
      >
        <DecoratedAvatar user={person.id} version={look.version} size={26} decoration={look.decoration} t={-1} />
        <div class="noshrink" style="{nameStyle(look.font, FONT + 1)}font-weight:600;color:{rgb(look.color)}">{look.name}</div>
        <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">@{person.username}</div>
      </div>
    {/each}
  </div>
{:else if shortcodes.length > 0}
  <!-- `:shortcode` completions (`suggestions`). -->
  <div class="suggest" role="presentation" onpointerdown={(e) => e.preventDefault()} style="bottom:{58 + raised}px;border-radius:{rad(10)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.8)}">
    <div class="suggest-title" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
      {app.layout.mobile ? 'Emojis · toque para escolher' : 'Emojis · Tab ou Enter para escolher'}
    </div>
    {#each shortcodes as emoji, i (i)}
      <div
        class="suggest-row"
        role="presentation"
        onclick={(e) => {
          e.stopPropagation();
          completeShortcode(emoji.glyph);
        }}
        style="height:34px;border-radius:{rad(6)}px;--hover:{hover(p)};{i === chosen ? `background:${active(p)}` : ''}"
      >
        <div class="noshrink" style="font-size:{ts(20)}px">{emoji.glyph}</div>
        <div class="noshrink" style="font-size:{ts(FONT)}px;color:{rgb(p.text)}">{emojiCode(emoji)}</div>
        <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{emoji.name}</div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .suggest {
    position: absolute;
    left: 16px;
    right: 16px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    z-index: 5;
  }
  .suggest-title {
    padding: 4px 8px;
    font-weight: 600;
  }
  .suggest-row {
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .suggest-row:hover {
    background: var(--hover) !important;
  }
</style>
