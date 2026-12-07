<!-- Transient notifications at the bottom-right corner (`toast.rs`), over everything
     but the dialogs (priority 1500). Also what `render` does with `error`: once signed in,
     an error becomes an error toast. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { toast, toasts } from '../toasts.svelte';
  import ToastStack from './ToastStack.svelte';

  $effect(() => {
    if (app.user && app.error) {
      const error = app.error;
      app.error = null;
      toast('error', error);
    }
  });
</script>

{#if toasts.list.length > 0}<ToastStack />{/if}
