<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import {
    api,
    errorText,
    formatFreq,
    type FlexRadio,
    type RigConfig,
    type RigKind,
    type RigModel,
    type RigStatus,
    type SerialPort,
  } from "$lib/api";

  let {
    initial,
    status,
    onconnect,
    onclose,
  }: {
    initial: RigConfig;
    status: RigStatus;
    onconnect: (config: RigConfig) => void;
    onclose: () => void;
  } = $props();

  let config = $state<RigConfig>(untrack(() => $state.snapshot(initial)) as RigConfig);

  /** Microwave bands and their usual narrowband frequency in MHz, to suggest an offset. */
  const microwave: [string, number][] = [
    ["1.2G", 1296],
    ["2.3G", 2403],
    ["3.4G", 3398],
    ["5.7G", 5760],
    ["10G", 10368],
    ["24G", 24048],
    ["47G", 47088],
    ["75G", 76032],
    ["122G", 122250],
    ["134G", 134928],
    ["241G", 241920],
  ];

  function addTransverter() {
    const used = new Set(config.transverters.map((t) => t.band));
    const [band, mhz] = microwave.find(([b]) => b !== "1.2G" && !used.has(b)) ?? microwave[4];
    const code = config.transverters.reduce((n, t) => Math.max(n, (t.code ?? 0) + 1), 1);
    config.transverters.push({ band, offset_mhz: mhz - config.if_low_mhz, code });
  }

  function suggestOffset(i: number) {
    const mhz = microwave.find(([b]) => b === config.transverters[i].band)?.[1];
    if (mhz) config.transverters[i].offset_mhz = mhz - config.if_low_mhz;
  }

  function codeChanged(i: number, e: Event) {
    const text = (e.currentTarget as HTMLInputElement).value.trim();
    config.transverters[i].code = text === "" ? null : Math.max(0, Math.min(255, Math.round(+text) || 0));
  }

  function switchKindChanged(e: Event) {
    const kind = (e.currentTarget as HTMLSelectElement).value;
    if (kind === "numato") {
      config.band_switch = { kind: "numato", port: "", pins: 4, invert: false };
      untrack(refreshPorts);
    } else {
      config.band_switch = { kind: "manual" };
    }
  }

  const fmtMhz = (mhz: number) => (Number.isFinite(mhz) ? mhz.toFixed(3) : "?");

  const defaultPorts: Record<RigKind, number> = { none: 0, hamlib: 0, rigctld: 4532, flrig: 12345, tci: 50001, flex: 4992 };
  const bauds = [4800, 9600, 19200, 38400, 57600, 115200];

  let models = $state<RigModel[]>([]);
  let modelsError = $state("");
  let ports = $state<SerialPort[]>([]);
  let search = $state("");
  let otherPort = $state(false);

  let modelName = $derived.by(() => {
    const m = models.find((x) => x.id === config.model);
    return m ? `${m.mfg} ${m.model}` : "";
  });
  let shownModels = $derived.by(() => {
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    return models.filter((m) => {
      const text = `${m.mfg} ${m.model} ${m.id}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
  });
  let portMissing = $derived(!!config.serial_port && !ports.some((p) => p.path === config.serial_port));

  async function loadHamlib() {
    modelsError = "";
    try {
      [models, ports] = await Promise.all([models.length ? models : api.rigModels(), api.serialPorts()]);
    } catch (e) {
      modelsError = errorText(e);
    }
  }

  let radios = $state<FlexRadio[] | null>(null);
  let finding = $state(false);
  let findError = $state("");

  async function findRadios() {
    finding = true;
    findError = "";
    try {
      radios = await api.flexDiscover();
      if (radios.length === 1) pickRadio(radios[0]);
    } catch (e) {
      findError = errorText(e);
    } finally {
      finding = false;
    }
  }

  function pickRadio(r: FlexRadio) {
    config.host = r.ip;
    config.port = r.port;
  }

  const radioLabel = (r: FlexRadio) =>
    [r.model, r.nickname, r.callsign].filter(Boolean).join(" · ") + ` (${r.ip})`;

  async function refreshPorts() {
    ports = await api.serialPorts();
  }

  $effect(() => {
    if (config.kind === "hamlib") untrack(loadHamlib);
    else if (untrack(() => config.band_switch.kind) === "numato") untrack(refreshPorts);
  });

  function kindChanged() {
    if (defaultPorts[config.kind]) config.port = defaultPorts[config.kind];
  }

  function portChanged(e: Event) {
    const value = (e.currentTarget as HTMLSelectElement).value;
    otherPort = value === "";
    if (!otherPort) config.serial_port = value;
  }

  // macOS blocks local network access until the app is allowed in Privacy & Security.
  const isMac = navigator.userAgent.includes("Mac");
  const isWindows = navigator.userAgent.includes("Win");
</script>

<Modal title="Radio control" {onclose}>
  <div class="form">
    <label>
      Connect via
      <select bind:value={config.kind} onchange={kindChanged}>
        <option value="none">No radio (manual band and mode)</option>
        <option value="hamlib">Radio on a USB or serial port (Hamlib)</option>
        <option value="rigctld">Hamlib rigctld already running</option>
        <option value="flrig">FLRig</option>
        <option value="tci">TCI (cudaSDR, ExpertSDR, Thetis)</option>
        <option value="flex">FlexRadio (SmartSDR: 6000, 8000 and Aurora)</option>
      </select>
    </label>
    {#if config.kind === "hamlib"}
      {#if modelsError}
        <p class="bad">{modelsError}</p>
      {:else}
        <label>
          Radio model {#if modelName}<span class="muted">— {modelName}</span>{/if}
          <input bind:value={search} placeholder="Search, e.g. 9700 or Yaesu" />
          <select class="models" size="7" bind:value={config.model}>
            {#each shownModels as m (m.id)}
              <option value={m.id}>{m.mfg} {m.model}</option>
            {/each}
          </select>
        </label>
        <div class="row">
          <label>
            Serial port
            <select value={otherPort ? "" : config.serial_port} onchange={portChanged}>
              {#if !config.serial_port && !otherPort}
                <option value={config.serial_port} disabled>Choose…</option>
              {/if}
              {#each ports as p (p.path)}
                <option value={p.path}>{p.label}</option>
              {/each}
              {#if portMissing && !otherPort}
                <option value={config.serial_port}>{config.serial_port} (not found)</option>
              {/if}
              <option value="">Other…</option>
            </select>
          </label>
          <button class="refresh" onclick={refreshPorts} title="Look for serial ports again">Refresh</button>
        </div>
        {#if otherPort}
          <label>
            Port name
            <input class="mono" bind:value={config.serial_port} placeholder="/dev/ttyUSB0 or COM3" />
          </label>
        {/if}
        <div class="row">
          <label>
            Baud rate
            <select bind:value={config.baud}>
              <option value={0}>Radio's default</option>
              {#each bauds as b (b)}
                <option value={b}>{b}</option>
              {/each}
            </select>
          </label>
          <label>
            Poll interval (ms)
            <input type="number" bind:value={config.poll_ms} min="100" max="5000" step="100" />
          </label>
        </div>
        <label>
          Extra rigctld options
          <input class="mono" bind:value={config.rigctld_args} placeholder="optional, e.g. --set-conf=civaddr=0xA2" />
        </label>
        <p class="hint">
          {#if isWindows}
            The included Hamlib 4.7.2 is used for radio control, including microwave transverter frequencies.
          {:else}
            This computer's Hamlib is used for radio control. Microwave transverter frequencies need Hamlib 4.6.1 or later.
          {/if}
          If the radio doesn't answer, set the baud rate to match the radio's CAT or CI-V USB setting.
        </p>
      {/if}
    {:else if config.kind !== "none"}
      <div class="row">
        <label>Host <input bind:value={config.host} /></label>
        <label>Port <input type="number" bind:value={config.port} min="1" max="65535" /></label>
        {#if config.kind === "flex"}
          <button class="refresh" onclick={findRadios} disabled={finding} title="Listen for FlexRadios on this network">
            {finding ? "Looking…" : "Find radios"}
          </button>
        {/if}
      </div>
      {#if config.kind === "flex"}
        {#if findError}
          <p class="bad">{findError}</p>
        {:else if radios && radios.length === 0}
          <p class="bad">
            No FlexRadio answered. Check it's switched on and on the same network, or enter its IP address.
            {#if isMac}
              On a Mac, also check OpenVKCL is turned on in System Settings → Privacy &amp; Security → Local Network.
            {/if}
          </p>
        {:else if radios && radios.length > 1}
          <label>
            Radio
            <select onchange={(e) => pickRadio(radios![+(e.currentTarget as HTMLSelectElement).value])}>
              {#each radios as r, i (r.ip + r.port)}
                <option value={i} selected={r.ip === config.host}>{radioLabel(r)}</option>
              {/each}
            </select>
          </label>
        {:else if radios && radios.length === 1}
          <p class="status">Found {radioLabel(radios[0])}</p>
        {/if}
      {/if}
      {#if config.kind === "tci" || config.kind === "flex"}
        <label class="check">
          <input type="checkbox" bind:checked={config.spots} />
          Mark logged contacts on the SDR's band display
        </label>
      {:else}
        <label>
          Poll interval (ms)
          <input type="number" bind:value={config.poll_ms} min="100" max="5000" step="100" />
        </label>
      {/if}
      {#if config.kind === "tci"}
        <p class="hint">
          Enable the TCI server in your SDR software. cudaSDR listens on port 50001, ExpertSDR on 40001.
          The SDR pushes frequency and mode changes, so the entry line follows the radio instantly.
        </p>
      {:else if config.kind === "flex"}
        <p class="hint">
          OpenVKCL talks to the radio directly over the network (SmartSDR API, port 4992) and follows the transmit
          slice. SmartSDR or another client must have a slice open. No SmartSDR CAT or DAX needed.
        </p>
      {:else if config.kind === "rigctld"}
        <p class="hint">
          For a rigctld you start yourself, e.g. on another computer:
          <code>rigctld -m 3073 -r /dev/ttyUSB0 -s 19200</code> (on Windows use the COM port, e.g. <code>-r COM3</code>).
          Run <code>rigctl -l</code> to find your radio's model number.
        </p>
      {:else}
        <p class="hint">Start FLRig and configure your radio in it; OpenVKCL reads the frequency and mode over XML-RPC.</p>
      {/if}
    {/if}
    {#if config.kind !== "none"}
      <details class="xvtr" open={config.transverters.length > 0}>
        <summary>Transverters</summary>
        <p class="hint">
          While a transverter is in use and the radio is within the IF range, the band and frequency logged are the
          radio's frequency plus the offset. Outside the IF range (23 cm straight from the radio, say) the radio's own
          frequency is used.
        </p>
        <div class="if">
          <label>IF from (MHz) <input type="number" bind:value={config.if_low_mhz} step="1" /></label>
          <label>to (MHz) <input type="number" bind:value={config.if_high_mhz} step="1" /></label>
        </div>
        {#if config.transverters.length}
          <table>
            <thead>
              <tr>
                <th>Band</th>
                <th>Offset (MHz)</th>
                {#if config.band_switch.kind === "numato"}<th title="Band switch code that selects it">Code</th>{/if}
                <th>IF {fmtMhz(config.if_low_mhz)} becomes</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {#each config.transverters as t, i (i)}
                <tr>
                  <td>
                    <select bind:value={t.band} onchange={() => suggestOffset(i)}>
                      {#each microwave as [b] (b)}
                        <option value={b}>{b}</option>
                      {/each}
                      {#if !microwave.some(([b]) => b === t.band)}
                        <option value={t.band}>{t.band}</option>
                      {/if}
                    </select>
                  </td>
                  <td><input class="mono" type="number" bind:value={t.offset_mhz} step="0.001" /></td>
                  {#if config.band_switch.kind === "numato"}
                    <td>
                      <input class="mono code" type="number" min="0" max="255" value={t.code ?? ""} onchange={(e) => codeChanged(i, e)} />
                    </td>
                  {/if}
                  <td class="mono muted">{fmtMhz(config.if_low_mhz + t.offset_mhz)} MHz</td>
                  <td><button onclick={() => config.transverters.splice(i, 1)} title="Remove this transverter">✕</button></td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
        <button class="refresh" onclick={addTransverter}>Add transverter</button>
        <label>
          Band switch
          <select value={config.band_switch.kind} onchange={switchKindChanged}>
            <option value="manual">Manual: the band picked on the entry line</option>
            <option value="numato">Rotary switch on a Numato USB GPIO board</option>
          </select>
        </label>
        {#if config.band_switch.kind === "numato"}
          <div class="row">
            <label>
              GPIO board port
              <input class="mono" list="gpio-ports" bind:value={config.band_switch.port} placeholder="/dev/ttyACM0 or COM4" />
              <datalist id="gpio-ports">
                {#each ports as p (p.path)}
                  <option value={p.path}>{p.label}</option>
                {/each}
              </datalist>
            </label>
            <button class="refresh" onclick={refreshPorts} title="Look for serial ports again">Refresh</button>
          </div>
          <div class="row">
            <label>
              Input pins
              <input type="number" bind:value={config.band_switch.pins} min="1" max="8" />
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={config.band_switch.invert} />
              Inputs read low when selected
            </label>
          </div>
          <p class="hint">
            The switch code is the input pins read as a binary number, pin 0 the lowest bit. A code with no
            transverter, or no code at all, uses the radio's own frequency.
            {#if status.switch_error}
              <span class="bad">{status.switch_error}</span>
            {:else if status.switch_code != null}
              The switch reads code <b>{status.switch_code}</b>.
            {/if}
          </p>
        {/if}
      </details>
    {/if}
    <p class="status">
      Status:
      {#if status.connected && status.freq_hz == null}
        <span class="ok">connected</span> — no slice active. Open a slice in SmartSDR to follow it.
      {:else if status.connected}
        <span class="ok">connected</span> — {formatFreq(status.freq_hz)} kHz {status.rig_mode ?? ""}
        {#if status.if_hz != null}
          <span class="muted">(IF {formatFreq(status.if_hz)} kHz, {status.transverter} transverter)</span>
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
    <button class="primary" onclick={() => onconnect($state.snapshot(config) as RigConfig)}>
      {config.kind === "none" ? "Disconnect" : "Connect"}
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
    align-items: end;
  }
  .models {
    font-size: 0.85rem;
  }
  .xvtr > :global(*) + :global(*) {
    margin-top: 8px;
  }
  .xvtr summary {
    cursor: pointer;
    font-size: 0.9rem;
  }
  .if {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  table {
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  th {
    text-align: left;
    font-weight: normal;
    color: var(--muted);
    padding: 0 6px 2px 0;
  }
  td {
    padding: 2px 6px 2px 0;
  }
  td input {
    width: 7.5em;
  }
  td input.code {
    width: 4em;
  }
  .refresh {
    justify-self: start;
  }
  .hint {
    font-size: 0.8rem;
    color: var(--muted);
    margin: 0;
  }
  .muted {
    color: var(--muted);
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
