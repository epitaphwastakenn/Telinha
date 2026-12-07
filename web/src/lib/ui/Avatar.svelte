<!-- A round profile picture (`widgets::avatar`); the default picture until one loads. -->
<script lang="ts">
  import { avatarUrl } from '../api';
  let { user = null, version = 0, size }: { user?: string | null; version?: number; size: number } = $props();
  // The address that failed to load: a new picture (another version) is tried again.
  let failed = $state<string | null>(null);
  const url = $derived(user && version > 0 ? avatarUrl(user, version) : null);
  const src = $derived(url && failed !== url ? url : '/avatar.png');
</script>

<div class="avatar" style="width:{size}px;height:{size}px">
  <img {src} alt="" draggable="false" onerror={() => (failed = url)} />
</div>

<style>
  .avatar {
    border-radius: 9999px;
    overflow: hidden;
    flex-shrink: 0;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
