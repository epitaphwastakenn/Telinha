<!-- Transient notifications at the bottom-right corner (`toast.rs`), over everything
     but the dialogs (priority 1500). Also what `render` does with `error`: once signed in,
     an error becomes an error toast. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { toast, toasts } from '../toasts.svelte';
  import ToastStack from './ToastStack.svelte';

  $effect(() => {
    if (app.account.user && app.account.error) {
      const error = app.account.error;
      app.account.error = null;
      toast('error', error);
    }
  });
</script>

{#if toasts.list.length > 0}<ToastStack />{/if}
