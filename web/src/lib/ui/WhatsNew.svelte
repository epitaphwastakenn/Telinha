<!-- The "Novidades" dialog (`whatsnew.rs`), shown once after an update and from Settings →
     Conta (`openChangelog(since(null))`). Mounted while signed in: it also runs the check
     that opens it after an update. Priority 1700. -->
<script module lang="ts">
  import { lazy } from '../lazy.svelte';

  const dialogView = lazy(() => import('./WhatsNewDialog.svelte'));
</script>

<script lang="ts">
  import { app } from '../state.svelte';
  import { changelog, checkChangelog } from '../changelog.svelte';
  import Lazy from './Lazy.svelte';

  // Once signed in and booted: what changed since the version this user last ran.
  $effect(() => {
    if (app.account.user && !app.boot.booting && app.info.version) checkChangelog(app.updates.updatedFrom);
  });
</script>

{#if changelog.open}<Lazy view={dialogView} />{/if}
