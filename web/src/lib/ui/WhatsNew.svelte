<!-- The "Novidades" dialog (`whatsnew.rs`), shown once after an update and from Settings →
     Conta (`openChangelog(since(null))`). Mounted while signed in: it also runs the check
     that opens it after an update. Priority 1700. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { changelog, checkChangelog } from '../changelog.svelte';
  import WhatsNewDialog from './WhatsNewDialog.svelte';

  // Once signed in and booted: what changed since the version this user last ran.
  $effect(() => {
    if (app.user && !app.booting && app.version) checkChangelog(app.updated_from);
  });
</script>

{#if changelog.open}<WhatsNewDialog />{/if}
