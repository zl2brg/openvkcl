<script lang="ts">
  import { api, errorText, type RotatorStatus } from "$lib/api";

  let {
    status,
    stationLocator,
    remoteLocator = "",
    remoteCall = "",
    getTargetLocator,
    onerror,
  }: {
    status: RotatorStatus;
    stationLocator: string;
    /** Locator of the contact clicked in the log. */
    remoteLocator?: string;
    remoteCall?: string;
    getTargetLocator: () => string;
    onerror: (message: string) => void;
  } = $props();

  const W = 200;
  const H = 260;
  const LON0 = 165.5;
  const LON1 = 179.5;
  const LAT0 = -34;
  const LAT1 = -48;

  /** Simplified North Island, South Island and Stewart Island coastlines. */
  const LAND: [number, number][][] = [
    [
      [172.68, -34.43],
      [173.05, -34.42],
      [173.55, -34.92],
      [174.05, -35.25],
      [174.35, -35.75],
      [174.85, -36.25],
      [175.25, -36.55],
      [175.55, -36.9],
      [175.9, -36.75],
      [175.55, -37.1],
      [176.0, -37.25],
      [176.35, -37.7],
      [177.1, -37.55],
      [178.05, -37.55],
      [178.55, -37.7],
      [178.3, -38.25],
      [178.0, -38.75],
      [177.9, -39.15],
      [177.05, -39.25],
      [176.9, -39.55],
      [177.05, -39.95],
      [176.9, -40.25],
      [176.25, -40.55],
      [175.9, -41.15],
      [175.2, -41.62],
      [174.8, -41.35],
      [174.7, -41.05],
      [174.9, -40.7],
      [175.05, -40.2],
      [174.8, -39.9],
      [174.05, -39.35],
      [173.8, -39.05],
      [173.75, -39.28],
      [174.05, -39.1],
      [174.85, -39.05],
      [174.7, -38.7],
      [174.85, -38.2],
      [174.7, -37.8],
      [174.85, -37.2],
      [174.5, -36.8],
      [174.2, -36.4],
      [173.8, -35.9],
      [173.2, -35.2],
      [172.7, -34.7],
    ],
    [
      [172.68, -40.52],
      [173.05, -40.95],
      [173.75, -41.1],
      [174.05, -41.3],
      [174.28, -41.85],
      [173.95, -42.25],
      [173.3, -42.55],
      [173.25, -43.05],
      [172.75, -43.6],
      [173.05, -43.95],
      [172.7, -44.4],
      [171.25, -44.95],
      [170.55, -45.85],
      [170.05, -46.45],
      [169.25, -46.62],
      [168.35, -46.62],
      [167.7, -46.2],
      [166.7, -46.15],
      [166.45, -45.8],
      [166.85, -45.2],
      [167.25, -44.7],
      [168.05, -44.2],
      [168.55, -43.8],
      [169.25, -43.5],
      [170.25, -43.0],
      [171.25, -42.5],
      [171.85, -41.8],
      [172.35, -41.3],
      [172.7, -40.7],
    ],
    [
      [167.85, -46.7],
      [168.2, -46.7],
      [168.25, -47.15],
      [167.9, -47.28],
      [167.55, -47.05],
      [167.6, -46.75],
    ],
  ];

  let typed = $state("");
  let station = $state<[number, number] | null>(null);
  let onMap = $state(false);
  let remote = $state<[number, number] | null>(null);
  let mapEl: SVGSVGElement | undefined = $state();

  $effect(() => {
    const loc = stationLocator;
    station = null;
    onMap = false;
    if (!loc.trim()) return;
    Promise.all([api.locatorCenter(loc), api.locatorInNz(loc)]).then(([c, nz]) => {
      if (loc !== stationLocator) return;
      station = c;
      onMap = !!c && nz;
    });
  });

  $effect(() => {
    const loc = remoteLocator;
    remote = null;
    if (!loc.trim()) return;
    api.locatorCenter(loc).then((c) => {
      if (loc === remoteLocator) remote = c;
    });
  });

  function xy(lat: number, lon: number): [number, number] {
    return [((lon - LON0) / (LON1 - LON0)) * W, ((LAT0 - lat) / (LAT0 - LAT1)) * H];
  }

  function pathOf(ring: [number, number][]): string {
    return ring
      .map(([lon, lat], i) => {
        const [x, y] = xy(lat, lon);
        return `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`;
      })
      .join(" ") + " Z";
  }

  let origin = $derived(onMap && station ? xy(station[0], station[1]) : ([W / 2, H / 2] as [number, number]));
  let remoteOnMap = $derived(
    !!remote && remote[0] >= LAT1 && remote[0] <= LAT0 && remote[1] >= LON0 && remote[1] <= LON1,
  );
  let remoteXy = $derived(remoteOnMap && remote ? xy(remote[0], remote[1]) : null);

  function azText(az: number | null): string {
    return az == null ? "—" : `${az.toFixed(0)}°`;
  }

  async function point() {
    const loc = getTargetLocator().trim();
    if (!loc) {
      onerror("Enter a locator, or wait for a last-known or QRZ.com grid.");
      return;
    }
    try {
      await api.rotatorPointLocator(loc);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function go() {
    const az = Number(typed);
    if (!typed.trim() || !Number.isFinite(az)) {
      onerror("Enter an azimuth from 0 to 360.");
      return;
    }
    try {
      await api.rotatorSetAzimuth(az);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function stop() {
    try {
      await api.rotatorStop();
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function clickMap(e: MouseEvent) {
    if (!mapEl) return;
    const box = mapEl.getBoundingClientRect();
    const x = ((e.clientX - box.left) / box.width) * W;
    const y = ((e.clientY - box.top) / box.height) * H;
    const lon = LON0 + (x / W) * (LON1 - LON0);
    const lat = LAT0 - (y / H) * (LAT0 - LAT1);
    try {
      await api.rotatorPointLl(lat, lon);
    } catch (err) {
      onerror(errorText(err));
    }
  }

  function needle(az: number | null, len: number): string {
    if (az == null) return "";
    const rad = ((az - 90) * Math.PI) / 180;
    const [x, y] = origin;
    return `M${x} ${y} L${x + Math.cos(rad) * len} ${y + Math.sin(rad) * len}`;
  }
</script>

<section class="rotator">
  <h3>Rotator</h3>
  <p class="readout">
    <span class="mono">{azText(status.azimuth)}</span>
    {#if status.target != null}
      <span class="muted">→ {azText(status.target)}</span>
    {/if}
  </p>
  <p class="state" class:bad={!!status.error}>
    {#if status.connected}
      Connected
    {:else if status.error}
      {status.error}
    {:else}
      Not connected
    {/if}
  </p>
  <div class="controls">
    <button onclick={point} disabled={!status.connected} title="Turn to the locator on the entry line">Point</button>
    <input
      class="mono"
      bind:value={typed}
      placeholder="Az"
      inputmode="decimal"
      onkeydown={(e) => e.key === "Enter" && go()}
    />
    <button onclick={go} disabled={!status.connected}>Go</button>
    <button onclick={stop} disabled={!status.connected}>Stop</button>
  </div>
  {#if !stationLocator.trim()}
    <p class="note">Set your station locator in Setup to use the map.</p>
  {:else if !onMap}
    <p class="note">Station is off the New Zealand map. Click still sets a heading from your locator.</p>
  {/if}
  {#if remoteCall && remoteLocator && !remoteOnMap}
    <p class="note">{remoteCall} is off the New Zealand map.</p>
  {/if}
  <div
    class="mapwrap"
    role="button"
    tabindex="0"
    aria-label="New Zealand map. Click to turn the antenna."
    onclick={clickMap}
    onkeydown={(e) => {
      if (e.key === "Enter" || e.key === " ") e.preventDefault();
    }}
  >
  <svg
    bind:this={mapEl}
    class="map"
    viewBox="0 0 {W} {H}"
    aria-hidden="true"
  >
    <rect width={W} height={H} class="sea" />
    {#each LAND as ring, i (i)}
      <path d={pathOf(ring)} class="land" />
    {/each}
    {#if status.target != null}
      <path d={needle(status.target, 78)} class="target" />
    {/if}
    {#if status.azimuth != null}
      <path d={needle(status.azimuth, 70)} class="heading" />
    {/if}
    {#if onMap}
      <circle cx={origin[0]} cy={origin[1]} r="3.5" class="station" />
    {:else}
      <circle cx={origin[0]} cy={origin[1]} r="18" class="compass" />
      <text x={origin[0]} y={origin[1] - 22} class="n">N</text>
    {/if}
    {#if remoteXy}
      <circle cx={remoteXy[0]} cy={remoteXy[1]} r="4.5" class="remote" />
    {/if}
  </svg>
  </div>
</section>

<style>
  .rotator {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 10px 12px;
    flex: 0 0 auto;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 0.8rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--muted);
  }
  .readout {
    margin: 0;
    font-size: 1.4rem;
    font-weight: 700;
  }
  .state {
    margin: 2px 0 8px;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .state.bad {
    color: var(--bad);
  }
  .controls {
    display: grid;
    grid-template-columns: auto 1fr auto auto;
    gap: 6px;
    margin-bottom: 8px;
  }
  .controls input {
    min-width: 0;
    width: 100%;
  }
  .note {
    margin: 0 0 6px;
    font-size: 0.75rem;
    color: var(--muted);
  }
  .mapwrap {
    cursor: crosshair;
    border-radius: 4px;
  }
  .map {
    display: block;
    width: 100%;
    height: auto;
    max-height: 210px;
    pointer-events: none;
    border-radius: 4px;
  }
  .sea {
    fill: color-mix(in srgb, var(--accent) 12%, var(--panel-2));
  }
  .land {
    fill: color-mix(in srgb, var(--ok) 28%, var(--panel));
    stroke: var(--border);
    stroke-width: 1;
  }
  .heading {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.5;
    stroke-linecap: round;
  }
  .target {
    fill: none;
    stroke: var(--warn);
    stroke-width: 1.5;
    stroke-dasharray: 4 3;
    stroke-linecap: round;
  }
  .station {
    fill: var(--fg);
  }
  .remote {
    fill: var(--warn);
    stroke: var(--fg);
    stroke-width: 1;
  }
  .compass {
    fill: none;
    stroke: var(--muted);
    stroke-width: 1;
  }
  .n {
    fill: var(--muted);
    font-size: 10px;
    text-anchor: middle;
  }
  .muted {
    color: var(--muted);
    font-size: 0.9rem;
    font-weight: 500;
  }
</style>
