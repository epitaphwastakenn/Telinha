<!-- A settings row: what it is on the left, its dropdown on the right (`choice_row`). -->
<script lang="ts">
  import Dropdown from '../Dropdown.svelte';
  import RowText from './RowText.svelte';

  let {
    title,
    description,
    id,
    items,
    selected,
    onpick,
  }: { title: string; description: string; id: string; items: string[]; selected: number; onpick: (index: number) => void } = $props();
</script>

<div style="display:flex;align-items:center;gap:16px">
  <RowText {title} {description} />
  <Dropdown {id} {items} {selected} {onpick} />
</div>
