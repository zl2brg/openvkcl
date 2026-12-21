<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import { type RotatorConfig, type RotatorStatus } from "$lib/api";

  let {
    initial,
    status,
    onconnect,
    ondisconnect,
    onclose,
  }: {
    initial: RotatorConfig;
    status: RotatorStatus;
    onconnect: (config: RotatorConfig) => void;
    ondisconnect: () => void;
    onclose: () => void;
  } = $props();

  let config = $state<RotatorConfig>(untrack(() => $state.snapshot(initial)) as RotatorConfig);
</script>

<Modal title="Rotator control" {onclose}>
  <div class="form">
    <label class="check">
      <input type="checkbox" bind:checked={config.enabled} />
      Control PstRotator
    </label>
    <div class="row">
      <label>Host <input bind:value={config.host} disabled={!config.enabled} /></label>
      <label>Port <input type="number" bind:value={config.port} min="1" max="65534" disabled={!config.enabled} /></label>
    </div>
    <p class="hint">
      In PstRotator, enable UDP Control and leave the port at 12000 unless you change it here.
      OpenVKCL sends commands to that port and listens for the antenna position on the next port.
      Azimuth only: no elevation or satellite tracking.
    </p>
    <p class="status">
      Status:
      {#if !status.enabled}
        off
      {:else if status.connected}
        <span class="ok">connected</span>
        {#if status.azimuth != null}
          — {status.azimuth.toFixed(0)}°
        {/if}
      {:else if status.error}
        <span class="bad">{status.error}</span>
      {:else}
        not connected
      {/if}
    </p>
  </div>

  {#snippet footer()}
    <button onclick={onclose}>Close</button>
    {#if status.enabled}
      <button onclick={ondisconnect}>Disconnect</button>
    {/if}
    <button class="primary" onclick={() => onconnect($state.snapshot(config) as RotatorConfig)}>
      {config.enabled ? "Connect" : "Save"}
    </button>
  {/snippet}
</Modal>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.85rem;
  }
  label.check {
    flex-direction: row;
    align-items: center;
    gap: 8px;
  }
  .row {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: 8px;
  }
  .hint {
    font-size: 0.8rem;
    color: var(--muted);
    margin: 0;
  }
  .status {
    margin: 0;
    font-size: 0.85rem;
  }
  .ok {
    color: var(--ok);
  }
  .bad {
    color: var(--bad);
  }
</style>
