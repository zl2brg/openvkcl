<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, errorText, type RotatorStatus, type TropoStep } from "$lib/api";
  import {
    destination,
    HEPBURN_AU,
    readGrid,
    renderTropo,
    sample,
    TROPO_GRADIENT,
    TROPO_MAX,
    TROPO_MIN,
    TROPO_SOURCE,
    type Grid,
  } from "$lib/tropo";
  import worldmap from "$lib/worldmap.json";

  let {
    status,
    stationLocator,
    remoteLocator = "",
    remoteCall = "",
    onpoint,
    onerror,
  }: {
    status: RotatorStatus;
    stationLocator: string;
    /** Locator of the contact clicked in the log. */
    remoteLocator?: string;
    remoteCall?: string;
    /** Turn to the locator on the entry line. */
    onpoint: () => void;
    onerror: (message: string) => void;
  } = $props();

  const W = 240;
  const HALF = W / 2;
  const EARTH_KM = 6371;
  const RAD = Math.PI / 180;
  /** Distance from the station to the edge of the map, at each zoom step. */
  const RANGES_KM = [50, 100, 200, 300, 500, 750, 1000, 1500, 2000, 3000, 5000, 7500, 10000, 20000];
  const RANGE_KEY = "openvkcl.rotator.range";
  const TROPO_KEY = "openvkcl.rotator.tropo";
  /** The forecast list is refreshed this often while the overlay is on; F5LEN updates four times a day. */
  const TROPO_REFRESH_MS = 30 * 60_000;
  /** Near the antipode the projection spreads one point around the whole rim, so land beyond this is pulled in to it. */
  const MAX_C = 178 * RAD;

  type Vec = [number, number, number];
  type Shape = { pts: number[]; centre: Vec; cap: number };

  function unit(lat: number, lon: number): Vec {
    const p = lat * RAD;
    const l = lon * RAD;
    return [Math.cos(p) * Math.cos(l), Math.cos(p) * Math.sin(l), Math.sin(p)];
  }

  function angle(a: Vec, b: Vec): number {
    return Math.acos(Math.max(-1, Math.min(1, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])));
  }

  /** A coastline or border with the smallest cap around it, to skip shapes well off the map. */
  function shape(pts: number[]): Shape {
    const vs: Vec[] = [];
    const sum: Vec = [0, 0, 0];
    for (let i = 0; i < pts.length; i += 2) {
      const v = unit(pts[i + 1], pts[i]);
      vs.push(v);
      sum[0] += v[0];
      sum[1] += v[1];
      sum[2] += v[2];
    }
    const n = Math.hypot(...sum) || 1;
    const centre: Vec = [sum[0] / n, sum[1] / n, sum[2] / n];
    return { pts, centre, cap: Math.max(...vs.map((v) => angle(centre, v))) };
  }

  const LAND = worldmap.land.map(shape);
  const BORDERS = worldmap.borders.map(shape);

  function savedRange(): number {
    try {
      const r = Number(localStorage.getItem(RANGE_KEY));
      return RANGES_KM.includes(r) ? r : 1000;
    } catch {
      return 1000;
    }
  }
  let rangeKm = $state(savedRange());
  $effect(() => {
    try {
      localStorage.setItem(RANGE_KEY, String(rangeKm));
    } catch {
      // Not stored: the zoom lasts until the app closes.
    }
  });

  function zoom(step: number) {
    const i = RANGES_KM.indexOf(rangeKm) + step;
    rangeKm = RANGES_KM[Math.max(0, Math.min(RANGES_KM.length - 1, i))];
  }

  let typed = $state("");
  let station = $state<[number, number] | null>(null);
  let stationBad = $state(false);
  let remote = $state<[number, number] | null>(null);
  let hover = $state<{ az: number; km: number; n: number | null } | null>(null);
  let mapEl: SVGSVGElement | undefined = $state();
  let wrapEl: HTMLDivElement | undefined = $state();

  $effect(() => {
    const loc = stationLocator;
    station = null;
    stationBad = false;
    if (!loc.trim()) return;
    api.locatorCenter(loc).then((c) => {
      if (loc !== stationLocator) return;
      station = c;
      stationBad = !c;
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

  /** Great-circle bearing (degrees) and distance (km) from the station. */
  function bearingKm(from: [number, number], to: [number, number]): { az: number; km: number } {
    const [p1, p2] = [from[0] * RAD, to[0] * RAD];
    const dl = (to[1] - from[1]) * RAD;
    const y = Math.sin(dl) * Math.cos(p2);
    const x = Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl);
    const az = (Math.atan2(y, x) / RAD + 360) % 360;
    return { az, km: angle(unit(...from), unit(...to)) * EARTH_KM };
  }

  let remoteInfo = $derived(station && remote ? bearingKm(station, remote) : null);

  // A newly clicked contact beyond the edge zooms the map out to show it.
  let fitted = "";
  $effect(() => {
    if (!remoteInfo || remoteLocator === fitted) return;
    fitted = remoteLocator;
    const need = remoteInfo.km / 0.9;
    if (need > rangeKm) rangeKm = RANGES_KM.find((r) => r >= need) ?? RANGES_KM[RANGES_KM.length - 1];
  });

  /** Azimuthal equidistant projection centred on the station, so headings from the centre are true. */
  function projector(lat0: number, lon0: number, km: number): (lat: number, lon: number) => [number, number] {
    const s0 = Math.sin(lat0 * RAD);
    const c0 = Math.cos(lat0 * RAD);
    const scale = (EARTH_KM / km) * HALF;
    return (lat, lon) => {
      const p = lat * RAD;
      const dl = (lon - lon0) * RAD;
      const sp = Math.sin(p);
      const cp = Math.cos(p);
      const cdl = Math.cos(dl);
      const c = Math.acos(Math.max(-1, Math.min(1, s0 * sp + c0 * cp * cdl)));
      const ex = cp * Math.sin(dl);
      const ey = c0 * sp - s0 * cp * cdl;
      const len = Math.hypot(ex, ey);
      const r = Math.min(c, MAX_C) * scale;
      if (len < 1e-12) return c < 1 ? [HALF, HALF] : [HALF, HALF - r];
      return [HALF + (ex / len) * r, HALF - (ey / len) * r];
    };
  }

  let project = $derived(station ? projector(station[0], station[1], rangeKm) : null);

  /** Whether a point lies inside a ring, treating longitude and latitude as flat coordinates. */
  function inside(pts: number[], lat: number, lon: number): boolean {
    let isIn = false;
    for (let i = 0, j = pts.length - 2; i < pts.length; j = i, i += 2) {
      const [x1, y1, x2, y2] = [pts[i], pts[i + 1], pts[j], pts[j + 1]];
      if (y1 > lat !== y2 > lat && lon < ((x2 - x1) * (lat - y1)) / (y2 - y1) + x1) isIn = !isIn;
    }
    return isIn;
  }

  function pathOf(shapes: Shape[], close: boolean): string {
    if (!station || !project) return "";
    const here = unit(station[0], station[1]);
    const view = (rangeKm / EARTH_KM) * Math.SQRT2;
    const antiLat = -station[0];
    const antiLon = station[1] > 0 ? station[1] - 180 : station[1] + 180;
    const rim = MAX_C * (EARTH_KM / rangeKm) * HALF;
    let d = "";
    for (const s of shapes) {
      if (angle(here, s.centre) - s.cap > view) continue;
      for (let i = 0; i < s.pts.length; i += 2) {
        const [x, y] = project(s.pts[i + 1], s.pts[i]);
        d += `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`;
      }
      if (!close) continue;
      d += "Z";
      // Land around the antipode projects inside out: its outline circles the station and
      // the land lies between it and the rim, so the rim is added and filled even-odd.
      if (inside(s.pts, antiLat, antiLon)) {
        d += `M${HALF - rim} ${HALF}a${rim} ${rim} 0 1 0 ${2 * rim} 0a${rim} ${rim} 0 1 0 ${-2 * rim} 0Z`;
      }
    }
    return d;
  }

  let landPath = $derived(pathOf(LAND, true));
  let borderPath = $derived(pathOf(BORDERS, false));
  let remoteXy = $derived(project && remote ? project(remote[0], remote[1]) : null);

  let tropoOn = $state(savedTropo());
  let steps = $state<TropoStep[]>([]);
  let stepFile = $state("");
  /** Until a time is chosen, the forecast follows the current time. */
  let stepChosen = $state(false);
  let grid = $state.raw<Grid | null>(null);
  let tropoImage = $state("");
  let tropoNote = $state("");

  function savedTropo(): boolean {
    try {
      return localStorage.getItem(TROPO_KEY) === "on";
    } catch {
      return false;
    }
  }
  $effect(() => {
    try {
      localStorage.setItem(TROPO_KEY, tropoOn ? "on" : "off");
    } catch {
      // Not stored: the choice lasts until the app closes.
    }
  });

  /** The latest forecast already valid, or the first if none is yet. */
  function currentStep(list: TropoStep[]): string {
    const now = Date.now();
    let pick = list[0]?.file ?? "";
    for (const s of list) if (new Date(s.time).getTime() <= now) pick = s.file;
    return pick;
  }

  async function loadSteps() {
    try {
      const list = await api.tropoSteps();
      steps = list;
      if (!stepChosen || !list.some((s) => s.file === stepFile)) {
        stepChosen = false;
        stepFile = currentStep(list);
      }
    } catch (e) {
      tropoNote = errorText(e);
    }
  }

  $effect(() => {
    if (!tropoOn) return;
    loadSteps();
    const timer = setInterval(loadSteps, TROPO_REFRESH_MS);
    return () => clearInterval(timer);
  });

  $effect(() => {
    const file = stepFile;
    grid = null;
    if (!tropoOn || !file) return;
    tropoNote = "Loading the tropo forecast…";
    api.tropoGrid(file).then(
      (buf) => {
        if (file !== stepFile) return;
        grid = readGrid(buf);
        tropoNote = "";
      },
      (e) => {
        if (file === stepFile) tropoNote = errorText(e);
      },
    );
  });

  // Redrawn once zooming pauses: each drawing takes a noticeable fraction of a second.
  $effect(() => {
    if (!tropoOn || !grid || !station) {
      tropoImage = "";
      return;
    }
    const [g, at, km] = [grid, station, rangeKm];
    const timer = setTimeout(() => (tropoImage = renderTropo(g, at[0], at[1], km, W * 2)), 120);
    return () => clearTimeout(timer);
  });

  function stepText(s: TropoStep): string {
    const d = new Date(s.time);
    const day = d.toLocaleDateString("en-AU", { weekday: "short", timeZone: "UTC" });
    return `${day} ${String(d.getUTCHours()).padStart(2, "0")}Z`;
  }

  function azText(az: number | null): string {
    return az == null ? "—" : `${az.toFixed(0)}°`;
  }

  function kmText(km: number): string {
    return km < 10 ? `${km.toFixed(1)} km` : `${Math.round(km).toLocaleString()} km`;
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

  /** Heading and distance from the station to a point under the mouse. */
  function aim(e: MouseEvent): { az: number; km: number; n: number | null } | null {
    const m = mapEl?.getScreenCTM();
    if (!m) return null;
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    const dx = p.x - HALF;
    const dy = HALF - p.y;
    const km = (Math.hypot(dx, dy) / HALF) * rangeKm;
    let n: number | null = null;
    if (tropoOn && grid && station && km <= Math.PI * EARTH_KM) {
      const [lat, lon] = destination(station[0], station[1], Math.atan2(dx, dy), km / EARTH_KM);
      n = sample(grid, lat, lon);
    }
    return { az: (Math.atan2(dx, dy) / RAD + 360) % 360, km, n };
  }

  async function clickMap(e: MouseEvent) {
    const a = aim(e);
    if (!a) return;
    try {
      await api.rotatorSetAzimuth(Math.round(a.az));
    } catch (err) {
      onerror(errorText(err));
    }
  }

  let wheel = 0;
  $effect(() => {
    const el = wrapEl;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!station) return;
      e.preventDefault();
      wheel += e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY;
      if (Math.abs(wheel) < 50) return;
      zoom(wheel > 0 ? 1 : -1);
      wheel = 0;
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  });

  function keyMap(e: KeyboardEvent) {
    if (e.key === "Enter" || e.key === " ") e.preventDefault();
    else if (station && (e.key === "+" || e.key === "=")) zoom(-1);
    else if (station && (e.key === "-" || e.key === "_")) zoom(1);
  }

  function needle(az: number | null, len: number): string {
    if (az == null) return "";
    const rad = (az - 90) * RAD;
    return `M${HALF} ${HALF} L${HALF + Math.cos(rad) * len} ${HALF + Math.sin(rad) * len}`;
  }
</script>

<section class="rotator">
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
    <button onclick={onpoint} disabled={!status.connected} title="Turn to the locator on the entry line">Point</button>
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
  {:else if stationBad}
    <p class="note">Station locator {stationLocator} is not valid. Click still sets a heading.</p>
  {/if}
  {#if remoteCall && remoteInfo}
    <p class="note">
      {remoteCall}: <span class="mono">{azText(remoteInfo.az)}</span>, {kmText(remoteInfo.km)}
    </p>
  {/if}
  <div
    bind:this={wrapEl}
    class="mapwrap"
    role="button"
    tabindex="0"
    aria-label="Map centred on the station. Click to turn the antenna; scroll or press + and − to zoom."
    onclick={clickMap}
    onkeydown={keyMap}
    onmousemove={(e) => (hover = aim(e))}
    onmouseleave={() => (hover = null)}
  >
    <svg bind:this={mapEl} class="map" viewBox="0 0 {W} {W}" aria-hidden="true">
      <clipPath id="rotator-map-clip"><rect width={W} height={W} rx="4" /></clipPath>
      <g clip-path="url(#rotator-map-clip)">
        <rect width={W} height={W} class="sea" />
        {#if station}
          <path d={landPath} class="land" />
          {#if tropoImage}
            <image href={tropoImage} width={W} height={W} />
            <path d={landPath} class="coast" />
          {/if}
          <path d={borderPath} class="border" />
          <circle cx={HALF} cy={HALF} r={HALF / 2} class="ring" />
          <circle cx={HALF} cy={HALF} r={HALF} class="ring" />
        {:else}
          <circle cx={HALF} cy={HALF} r="18" class="compass" />
        {/if}
        <text x={HALF} y="10" class="n">N</text>
        {#if status.target != null}
          <path d={needle(status.target, W)} class="target" />
        {/if}
        {#if status.azimuth != null}
          <path d={needle(status.azimuth, W)} class="heading" />
        {/if}
        {#if station}
          <circle cx={HALF} cy={HALF} r="3" class="station" />
        {/if}
        {#if remoteXy}
          <circle cx={remoteXy[0]} cy={remoteXy[1]} r="4" class="remote" />
        {/if}
      </g>
    </svg>
  </div>
  {#if station}
    <div class="zoom">
      <button onclick={() => zoom(-1)} disabled={rangeKm === RANGES_KM[0]} title="Zoom in">+</button>
      <button onclick={() => zoom(1)} disabled={rangeKm === RANGES_KM[RANGES_KM.length - 1]} title="Zoom out">−</button>
      <span class="muted" title="Distance from the station to the edge of the map">{kmText(rangeKm)}</span>
      {#if hover}
        <span class="mono hover">
          {azText(hover.az)}{hover.km <= Math.PI * EARTH_KM ? `, ${kmText(hover.km)}` : ""}{hover.n != null
            ? `, N ${hover.n.toFixed(0)}`
            : ""}
        </span>
      {/if}
    </div>
    <div class="tropo">
      <label title="F5LEN's tropospheric forecast: average refractive index">
        <input type="checkbox" bind:checked={tropoOn} /> Tropo
      </label>
      {#if tropoOn && steps.length}
        <select
          bind:value={stepFile}
          onchange={() => (stepChosen = true)}
          title="Forecast time (UTC)"
        >
          {#each steps as s (s.file)}
            <option value={s.file}>{stepText(s)}</option>
          {/each}
        </select>
      {/if}
      <span class="links">
        {#if tropoOn}
          <a href={TROPO_SOURCE} onclick={(e) => (e.preventDefault(), openUrl(TROPO_SOURCE))}>F5LEN</a>
        {/if}
        <a href={HEPBURN_AU} onclick={(e) => (e.preventDefault(), openUrl(HEPBURN_AU))} title="Hepburn tropo chart for Australia and New Zealand, in the browser">Hepburn</a>
      </span>
    </div>
    {#if tropoOn}
      {#if tropoNote}
        <p class="note">{tropoNote}</p>
      {:else if grid}
        <div class="legend" title="Average refractive index, as on F5LEN's map">
          <span class="mono">{TROPO_MIN}</span>
          <span class="bar" style:background={TROPO_GRADIENT}></span>
          <span class="mono">{TROPO_MAX}</span>
        </div>
      {/if}
    {/if}
  {/if}
</section>

<style>
  .rotator {
    display: flex;
    flex-direction: column;
    height: 100%;
    box-sizing: border-box;
    background: var(--panel);
    padding: 10px 12px;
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
    flex: 1;
    min-height: 0;
    cursor: crosshair;
    border-radius: 4px;
  }
  .map {
    display: block;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .sea {
    fill: color-mix(in srgb, var(--accent) 12%, var(--panel-2));
  }
  .land {
    fill: color-mix(in srgb, var(--ok) 28%, var(--panel));
    fill-rule: evenodd;
  }
  .coast {
    fill: none;
    stroke: color-mix(in srgb, var(--fg) 45%, transparent);
    stroke-width: 0.5;
  }
  .tropo {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    font-size: 0.8rem;
  }
  .tropo label {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .tropo select {
    font-size: 0.8rem;
  }
  .links {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
    font-size: 0.7rem;
    color: var(--muted);
  }
  .legend .bar {
    flex: 1;
    height: 8px;
    border-radius: 2px;
  }
  .border {
    fill: none;
    stroke: var(--border);
    stroke-width: 0.75;
  }
  .ring {
    fill: none;
    stroke: var(--muted);
    stroke-width: 0.5;
    stroke-dasharray: 2 3;
    opacity: 0.6;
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
  .zoom {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
  }
  .zoom button {
    width: 1.8rem;
    padding-left: 0;
    padding-right: 0;
  }
  .hover {
    margin-left: auto;
    font-size: 0.8rem;
  }
  .muted {
    color: var(--muted);
    font-size: 0.9rem;
    font-weight: 500;
  }
</style>
