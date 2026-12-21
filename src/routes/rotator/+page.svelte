<script lang="ts">
  import { onMount } from "svelte";
  import { emitTo, listen } from "@tauri-apps/api/event";
  import {
    api,
    emptyRotator,
    errorText,
    ROTATOR_CONTEXT_EVENT,
    ROTATOR_POINT_EVENT,
    ROTATOR_READY_EVENT,
    ROTATOR_STATUS_EVENT,
    type RotatorContext,
    type RotatorStatus,
  } from "$lib/api";
  import RotatorPanel from "$lib/components/RotatorPanel.svelte";

  let status = $state<RotatorStatus>(emptyRotator());
  let context = $state<RotatorContext>({ station: "", call: "", locator: "" });
  let error = $state("");
  let errorTimer: ReturnType<typeof setTimeout> | undefined;

  function say(message: string) {
    error = message;
    clearTimeout(errorTimer);
    errorTimer = setTimeout(() => (error = ""), 6000);
  }

  onMount(() => {
    const unlistenStatus = listen<RotatorStatus>(ROTATOR_STATUS_EVENT, (e) => (status = e.payload));
    const unlistenContext = listen<RotatorContext>(ROTATOR_CONTEXT_EVENT, (e) => (context = e.payload));
    api.rotatorStatus().then((s) => (status = s), (e) => say(errorText(e)));
    unlistenContext.then(() => emitTo("main", ROTATOR_READY_EVENT));
    return () => {
      clearTimeout(errorTimer);
      unlistenStatus.then((f) => f());
      unlistenContext.then((f) => f());
    };
  });
</script>

<svelte:head>
  <title>OpenVKCL Rotator</title>
</svelte:head>

<div class="window">
  <RotatorPanel
    {status}
    stationLocator={context.station}
    remoteLocator={context.locator}
    remoteCall={context.call}
    onpoint={() => emitTo("main", ROTATOR_POINT_EVENT)}
    onerror={say}
  />
  {#if error}
    <p class="error">{error}</p>
  {/if}
</div>

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--panel);
  }
  .window > :global(.rotator) {
    flex: 1;
    min-height: 0;
  }
  .error {
    margin: 0;
    padding: 4px 12px 8px;
    font-size: 0.8rem;
    color: var(--bad);
  }
</style>
