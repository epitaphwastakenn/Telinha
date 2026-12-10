<script lang="ts">
  import type { LazyView } from '../lazy.svelte';

  let { view, when = true, ...rest }: { view: LazyView; when?: boolean } & Record<string, unknown> = $props();

  $effect.pre(() => {
    if (when) view.request();
  });
  const Loaded = $derived(view.component);
</script>

{#if Loaded}<Loaded {...rest} />{/if}
