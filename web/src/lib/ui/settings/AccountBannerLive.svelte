<!-- `AccountBanner` with the clock running: for a themed profile's scene, which moves. -->
<script lang="ts">
  import { clock, useClock } from '../../anim.svelte';
  import AccountBanner from './AccountBanner.svelte';

  let { image, color, theme }: { image: string | null; color: number | null; theme: string | null } = $props();
  useClock();
</script>

<AccountBanner {image} {color} {theme} t={clock.t} />
