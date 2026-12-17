<script lang="ts">
  import { onMount } from "svelte";
  import { clockText, zoneLabel } from "$lib/api";

  // Own timer so a once-a-second tick does not re-render the rest of the app.
  let now = $state(new Date());
  onMount(() => {
    const id = setInterval(() => (now = new Date()), 1000);
    return () => clearInterval(id);
  });
</script>

<span class="clock mono">{clockText(now)} {zoneLabel()}</span>

<style>
  .clock {
    font-size: 1.05rem;
    padding: 0;
    color: inherit;
  }
</style>
