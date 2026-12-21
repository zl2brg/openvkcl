<script lang="ts">
  import { tick } from "svelte";
  import {
    dateText,
    dateTimeText,
    hhmm,
    parseDateTimeText,
    rangeTest,
    zoneLabel,
    type ContestDef,
    type DateRange,
    type Qso,
    type QsoRow,
  } from "$lib/api";
  import Countdown from "./Countdown.svelte";

  let {
    rows,
    contest,
    highlight = "",
    picked = 0,
    band = "",
    range = $bindable({ from: "", to: "" }),
    onedit,
    ondelete,
    onsave,
    onallow,
    oncall,
    onerror,
    ondone,
  }: {
    rows: QsoRow[];
    contest: ContestDef;
    /** Rows with this call are highlighted. */
    highlight?: string;
    /** Contact whose remote station is shown on the rotator map. */
    picked?: number;
    /** The band selected on the entry line. Empty when there is no entry line. */
    band?: string;
    /** Dates to show the log between, in general logs. */
    range?: DateRange;
    onedit: (row: QsoRow) => void;
    /** Clicking a callsign, when the rotator can point at that contact. */
    oncall?: (row: QsoRow) => void;
    ondelete: (row: QsoRow) => void;
    /** One field of a contact changed in the list. */
    onsave: (qso: Qso) => void;
    /** False when this station may not change the contact. Already explains why. */
    onallow?: (row: QsoRow) => boolean;
    onerror?: (message: string) => void;
    /** Escape in an empty search box, to hand focus back. */
    ondone?: () => void;
  } = $props();

  type Field =
    | "time"
    | "band"
    | "mode"
    | "call"
    | "sent_rst"
    | "sent_nr"
    | "sent_exch"
    | "sent_locator"
    | "rcvd_rst"
    | "rcvd_nr"
    | "rcvd_exch"
    | "rcvd_locator"
    | "name"
    | "comment";

  const FIELD_LABEL: Record<Field, string> = {
    time: "time",
    band: "band",
    mode: "mode",
    call: "callsign",
    sent_rst: "RST sent",
    sent_nr: "number sent",
    sent_exch: "exchange sent",
    sent_locator: "locator sent",
    rcvd_rst: "RST received",
    rcvd_nr: "number received",
    rcvd_exch: "exchange received",
    rcvd_locator: "locator received",
    name: "name",
    comment: "comment",
  };

  let editing = $state<{ id: number; field: Field } | null>(null);
  let draft = $state("");
  let editInput = $state<HTMLInputElement | HTMLSelectElement | undefined>(undefined);
  /** Escape drops the edit; the blur that follows must not save it. */
  let skipCommit = false;

  let hasRst = $derived(!contest.generic || contest.exchange.includes("rst"));
  let hasNr = $derived(contest.exchange.includes("serial"));
  let hasExch = $derived(contest.exchange.includes("number") || contest.exchange.includes("text"));
  let hasLoc = $derived(contest.exchange.includes("locator"));
  let hasRework = $derived(contest.rework.kind !== "never");
  let general = $derived(contest.general);
  // Each row's numbered wrapper is kept while the row and its number stay the
  // same, so after a change Svelte only redraws the rows that differ, not all of them.
  const wrappers = new WeakMap<QsoRow, { r: QsoRow; n: number }>();
  let newestFirst = $derived.by(() => {
    const out = new Array<{ r: QsoRow; n: number }>(rows.length);
    for (let i = rows.length - 1, j = 0; i >= 0; i--, j++) {
      const r = rows[i];
      let w = wrappers.get(r);
      if (!w || w.n !== i + 1) {
        w = { r, n: i + 1 };
        wrappers.set(r, w);
      }
      out[j] = w;
    }
    return out;
  });

  let search = $state("");
  /** When on, the log lists only contacts on `band`. */
  let thisBand = $state(false);
  let searchBox: HTMLInputElement;
  let query = $derived(search.trim().toUpperCase());
  let dated = $derived(general && !!(range.from || range.to));
  let bandOnly = $derived(thisBand && !!band);

  /** A general log also finds countries and names, e.g. "japan". */
  function matches(r: QsoRow): boolean {
    if (r.call.toUpperCase().includes(query)) return true;
    return general && [r.country ?? "", r.name].some((x) => x.toUpperCase().includes(query));
  }

  // Numbered before filtering, so a match keeps its place in the log.
  let matching = $derived.by(() => {
    const inRange = dated ? rangeTest(range) : null;
    return newestFirst.filter(
      ({ r }) => (!query || matches(r)) && (!inRange || inRange(r.time)) && (!bandOnly || r.band === band),
    );
  });

  // Long logs show a page at a time: thousands of rows make the table slow.
  const PAGE = 500;
  let limit = $state(PAGE);
  $effect(() => {
    query;
    range.from;
    range.to;
    sort;
    bandOnly;
    band;
    limit = PAGE;
  });

  /** The right-click menu: which contact, where, and whether Delete was clicked once. */
  let menu = $state<{ row: QsoRow; x: number; y: number; confirming: boolean } | null>(null);
  let menuEl: HTMLDivElement | undefined = $state();

  function openMenu(e: MouseEvent, row: QsoRow) {
    e.preventDefault();
    // Keep it on screen near the window's right and bottom edges.
    menu = { row, x: Math.min(e.clientX, innerWidth - 200), y: Math.min(e.clientY, innerHeight - 90), confirming: false };
  }

  function closeMenu() {
    menu = null;
  }

  function menuEdit() {
    const row = menu!.row;
    closeMenu();
    onedit(row);
  }

  /** The first click asks, the second deletes. */
  function menuDelete() {
    if (!menu!.confirming) {
      menu!.confirming = true;
      return;
    }
    const row = menu!.row;
    closeMenu();
    ondelete(row);
  }

  function onWindowPointerdown(e: PointerEvent) {
    if (menu && !menuEl?.contains(e.target as Node)) closeMenu();
  }

  function shownValue(r: QsoRow, field: Field): string {
    if (field === "time") return general ? `${dateText(r.time)} ${hhmm(r.time)}` : hhmm(r.time);
    return r[field] ?? "";
  }

  function editValue(r: QsoRow, field: Field): string {
    return field === "time" ? dateTimeText(r.time) : (r[field] ?? "");
  }

  function choices(list: string[], current: string): string[] {
    return list.includes(current) ? list : [...list, current];
  }

  function qsoFrom(r: QsoRow, patch: Partial<Qso>): Qso {
    return {
      id: r.id,
      time: r.time,
      call: r.call,
      band: r.band,
      mode: r.mode,
      freq_khz: r.freq_khz,
      sent_rst: r.sent_rst,
      sent_nr: r.sent_nr,
      sent_locator: r.sent_locator,
      rcvd_rst: r.rcvd_rst,
      rcvd_nr: r.rcvd_nr,
      rcvd_locator: r.rcvd_locator,
      operator: r.operator,
      sent_exch: r.sent_exch,
      rcvd_exch: r.rcvd_exch,
      name: r.name,
      qth: r.qth,
      comment: r.comment,
      qsl_sent: r.qsl_sent,
      qsl_rcvd: r.qsl_rcvd,
      lotw_sent: r.lotw_sent,
      lotw_rcvd: r.lotw_rcvd,
      eqsl_sent: r.eqsl_sent,
      eqsl_rcvd: r.eqsl_rcvd,
      ...patch,
    };
  }

  async function begin(e: Event, r: QsoRow, field: Field) {
    e.stopPropagation();
    if (editing?.id === r.id && editing.field === field) return;
    if (onallow && !onallow(r)) return;
    editing = { id: r.id, field };
    draft = editValue(r, field);
    await tick();
    const el = editInput;
    el?.focus();
    if (el instanceof HTMLInputElement) el.select();
    else if (el instanceof HTMLSelectElement) {
      try {
        el.showPicker();
      } catch {
        // The menu still opens on the next click.
      }
    }
  }

  function commit(r: QsoRow) {
    if (skipCommit) {
      skipCommit = false;
      return;
    }
    if (!editing || editing.id !== r.id) return;
    const field = editing.field;
    const raw = draft;
    editing = null;
    const upper = field === "call" || field.endsWith("locator");
    const value = upper ? raw.trim().toUpperCase() : raw.trim();
    if (field === "time") {
      if (value === dateTimeText(r.time)) return;
      const iso = parseDateTimeText(value);
      if (!iso) {
        onerror?.(`Time must be YYYY-MM-DD HH:MM (${zoneLabel()}).`);
        return;
      }
      if (iso !== r.time) onsave(qsoFrom(r, { time: iso }));
      return;
    }
    if (!value && field === "call") {
      onerror?.("A contact needs a callsign.");
      return;
    }
    if (value === (r[field] ?? "")) return;
    onsave(qsoFrom(r, { [field]: value }));
  }

  /** The first click of a double-click has already opened the field, so the second click lands here. */
  function openWhole(e: MouseEvent, r: QsoRow) {
    e.stopPropagation();
    skipCommit = true;
    editing = null;
    onedit(r);
  }

  function onEditKey(e: KeyboardEvent, r: QsoRow) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      skipCommit = true;
      editing = null;
    } else if (e.key === "Enter") {
      e.preventDefault();
      commit(r);
    }
  }

  function onWindowKeydown(e: KeyboardEvent) {
    if (editing && e.key === "Escape") {
      e.preventDefault();
      editing = null;
      return;
    }
    if (menu && e.key === "Escape") {
      e.preventDefault();
      closeMenu();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f" && !document.querySelector("[role=dialog]")) {
      e.preventDefault();
      searchBox.focus();
      searchBox.select();
    }
  }

  /** Escape clears the search, and a second Escape goes back to the entry line. */
  function onSearchKeydown(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.preventDefault();
    if (search) search = "";
    else ondone?.();
  }

  type SortValue = string | number | null;
  interface Column {
    key: string;
    label: string;
    num?: boolean;
    /** Fixed width, in general logs; columns without one share what's left. */
    width?: string;
    /** Left out in narrow windows. */
    optional?: boolean;
    /** What the column sorts by; null (no value) always sorts last. */
    value: (r: QsoRow, n: number) => SortValue;
  }

  /** Absolute re-work time for sorting; each cell owns its own countdown tick. */
  function reworkMs(r: QsoRow): number | null {
    return r.rework_at ? new Date(r.rework_at).getTime() : null;
  }

  const text = (s: string) => s.trim() || null;
  const exchange = (rst: string, nr: string, exch: string, loc: string) =>
    text([rst, hasNr ? nr : "", hasExch ? exch : "", hasLoc ? loc : ""].join(" "));

  function bandIndex(band: string): SortValue {
    const i = contest.bands.indexOf(band);
    return i < 0 ? text(band) : i;
  }

  function countryTitle(r: QsoRow): string {
    if (!r.country) return "";
    const zones = [r.cont, r.cqz ? `CQ ${r.cqz}` : "", r.ituz ? `ITU ${r.ituz}` : ""].filter(Boolean).join(" · ");
    return `${r.country} (DXCC ${r.dxcc})${zones ? ` · ${zones}` : ""}`;
  }

  // Below this window width the Comment column is left out, and Name takes the spare room.
  // Country, Name and Comment each have a width. Without one they shared the spare room
  // three ways, which pushed Sent and Rcvd into the middle of the row.
  const WIDE = 1250;
  let windowWidth = $state(WIDE);
  let showComment = $derived(windowWidth >= WIDE);

  let timeLabel = $derived(zoneLabel() === "UTC" ? "UTC" : "Local");
  let generalColumns = $derived<Column[]>([
    { key: "n", label: "#", num: true, width: "4.2rem", value: (_, n) => n },
    { key: "time", label: timeLabel, width: "10rem", value: (r) => new Date(r.time).getTime() },
    { key: "band", label: "Band", width: "4.4rem", value: (r) => bandIndex(r.band) },
    { key: "mode", label: "Mode", width: "4.6rem", value: (r) => text(r.mode) },
    { key: "call", label: "Call", width: "7rem", value: (r) => text(r.call) },
    { key: "country", label: "Country", width: "14rem", value: (r) => text(r.country ?? "") },
    { key: "sent", label: "Sent", width: "4.4rem", value: (r) => text(r.sent_rst) },
    { key: "rcvd", label: "Rcvd", width: "4.4rem", value: (r) => text(r.rcvd_rst) },
    { key: "name", label: "Name", width: showComment ? "12rem" : undefined, value: (r) => text(r.name) },
    { key: "comment", label: "Comment", optional: true, width: "22rem", value: (r) => text(r.comment) },
  ]);

  let contestColumns = $derived<Column[]>([
    { key: "n", label: "#", num: true, value: (_, n) => n },
    { key: "time", label: timeLabel, value: (r) => new Date(r.time).getTime() },
    // In the contest's band order (160m before 80m), not alphabetical.
    { key: "band", label: "Band", value: (r) => bandIndex(r.band) },
    { key: "mode", label: "Mode", value: (r) => text(r.mode) },
    { key: "call", label: "Call", value: (r) => text(r.call) },
    ...(hasRework ? [{ key: "rework", label: "Again in", value: reworkMs }] : []),
    { key: "sent", label: "Sent", value: (r) => exchange(r.sent_rst, r.sent_nr, r.sent_exch, r.sent_locator) },
    { key: "rcvd", label: "Rcvd", value: (r) => exchange(r.rcvd_rst, r.rcvd_nr, r.rcvd_exch, r.rcvd_locator) },
    ...(hasLoc ? [{ key: "km", label: "km", num: true, value: (r: QsoRow) => r.distance_km }] : []),
    { key: "pts", label: "Pts", num: true, value: (r) => r.points },
    { key: "status", label: "Status", value: (r) => text(status(r).text) },
  ]);
  let columns = $derived(
    general ? generalColumns.filter((c) => !c.optional || showComment) : contestColumns,
  );

  /** The sorted column and direction; null keeps the log's newest-first order. */
  let sort = $state<{ key: string; dir: 1 | -1 } | null>(null);

  /** Each click on a header goes ascending, descending, then back to log order. */
  function toggleSort(key: string) {
    if (sort?.key !== key) sort = { key, dir: 1 };
    else if (sort.dir === 1) sort = { key, dir: -1 };
    else sort = null;
  }

  // Numbers inside text compare as numbers, so "59 9" sorts before "59 10".
  const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

  function compare(a: SortValue, b: SortValue): number {
    if (typeof a === "number" && typeof b === "number") return a - b;
    if (typeof a === "number") return -1;
    if (typeof b === "number") return 1;
    return collator.compare(a ?? "", b ?? "");
  }

  let shown = $derived.by(() => {
    const col = sort && columns.find((c) => c.key === sort!.key);
    if (!sort || !col) return matching;
    const dir = sort.dir;
    // A stable sort, so equal values and rows with no value keep the newest-first order.
    return [...matching].sort((a, b) => {
      const va = col.value(a.r, a.n);
      const vb = col.value(b.r, b.n);
      if (va === null || vb === null) return (va === null ? 1 : 0) - (vb === null ? 1 : 0);
      return compare(va, vb) * dir;
    });
  });

  function sortTitle(c: Column) {
    if (sort?.key !== c.key) return `Sort by ${c.label}`;
    return sort.dir === 1
      ? `Sorted by ${c.label}, ascending. Click for descending`
      : `Sorted by ${c.label}, descending. Click for log order`;
  }

  function status(r: QsoRow): { text: string; cls: string; title: string } {
    if (r.invalid) return { text: "INVALID", cls: "bad", title: r.invalid };
    if (r.dupe) return { text: "DUPE", cls: "bad", title: "Duplicate contact" };
    if (r.warning) return { text: "CHECK", cls: "warn", title: r.warning };
    if (r.new_mult) return { text: `MULT ${r.mult}`, cls: "mult", title: "New multiplier" };
    return { text: "", cls: "", title: "" };
  }

  function reworkTitle(r: QsoRow) {
    const per = contest.rework.per.includes("band") ? ` on ${r.band} ${r.mode}` : "";
    return `${r.call} can be worked again${per} at ${hhmm(r.rework_at!)}`;
  }

  function points(p: number) {
    return p % 1 ? p.toFixed(1) : p.toFixed(0);
  }
</script>

<svelte:window
  onkeydown={onWindowKeydown}
  onpointerdown={onWindowPointerdown}
  onblur={closeMenu}
  onresize={closeMenu}
  bind:innerWidth={windowWidth}
/>

<div class="log">
  <div class="search">
    <input
      bind:this={searchBox}
      bind:value={search}
      onkeydown={onSearchKeydown}
      class="mono"
      type="search"
      placeholder="Search log"
      aria-label={general ? "Search the log by callsign, country or name" : "Search the log by callsign"}
      title="Find a {general ? 'callsign, country or name' : 'callsign'} in the log (Ctrl+F / ⌘F). Esc clears."
      spellcheck="false"
      autocomplete="off"
    />
    {#if general}
      <label class="date">
        From
        <input type="date" bind:value={range.from} max={range.to || undefined} title="Show contacts from this date ({zoneLabel()})" />
      </label>
      <label class="date">
        To
        <input type="date" bind:value={range.to} min={range.from || undefined} title="Show contacts up to this date ({zoneLabel()})" />
      </label>
      {#if dated}
        <button class="clear" onclick={() => (range = { from: "", to: "" })} title="Show all dates">Clear dates</button>
      {/if}
    {/if}
    {#if band}
      <label class="band" title="Show only contacts on {band}">
        <input type="checkbox" bind:checked={thisBand} />
        Current band ({band})
      </label>
    {/if}
    {#if query || dated || bandOnly}
      <span class="count">{matching.length.toLocaleString()} of {rows.length.toLocaleString()}</span>
    {/if}
  </div>
  {#snippet bit(r: QsoRow, field: Field)}
    {#if editing?.id === r.id && editing.field === field}
      {#if field === "band" || field === "mode"}
        <select
          class="cell"
          bind:this={editInput}
          bind:value={draft}
          onchange={() => commit(r)}
          onblur={() => commit(r)}
          onkeydown={(e) => onEditKey(e, r)}
          ondblclick={(e) => openWhole(e, r)}
        >
          {#each choices(field === "band" ? contest.bands : contest.modes, r[field]) as opt (opt)}
            <option value={opt}>{opt}</option>
          {/each}
        </select>
      {:else}
        <input
          class="cell"
          class:time={field === "time"}
          class:wide={field === "name" || field === "comment"}
          bind:this={editInput}
          bind:value={draft}
          onblur={() => commit(r)}
          onkeydown={(e) => onEditKey(e, r)}
          ondblclick={(e) => openWhole(e, r)}
          spellcheck="false"
          autocomplete="off"
          aria-label={FIELD_LABEL[field]}
        />
      {/if}
    {:else}<button
        type="button"
        class="token"
        class:empty={!shownValue(r, field)}
        title={field === "call" && oncall
          ? `Point the antenna at ${r.call}`
          : field === "comment" && r.comment
            ? r.comment
            : `Change ${FIELD_LABEL[field]}`}
        onclick={(e) => {
          if (field === "call" && oncall) {
            e.stopPropagation();
            oncall(r);
            return;
          }
          begin(e, r, field);
        }}
      >{shownValue(r, field) || "·"}</button>
    {/if}
  {/snippet}

  <div class="wrap" onscroll={closeMenu}>
    <table class:fit={general}>
      {#if general}
        <colgroup>
          {#each columns as c (c.key)}<col style:width={c.width} />{/each}
        </colgroup>
      {/if}
      <thead>
        <tr>
          {#each columns as c (c.key)}
            {@const dir = sort?.key === c.key ? sort.dir : 0}
            <th class:num={c.num} aria-sort={dir === 1 ? "ascending" : dir === -1 ? "descending" : "none"}>
              <button class="sort" onclick={() => toggleSort(c.key)} title={sortTitle(c)}>
                {c.label}<span class="arrow">{dir === 1 ? "▲" : dir === -1 ? "▼" : "↕"}</span>
              </button>
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each shown.slice(0, limit) as { r, n } (r.id)}
          {@const s = status(r)}
          <tr
            class:dim={r.dupe || !!r.invalid}
            class:hl={(highlight && r.call === highlight) || r.id === picked}
            class:menu-row={menu?.row.id === r.id}
            ondblclick={() => onedit(r)}
            oncontextmenu={(e) => openMenu(e, r)}
            title="Click a field to change it · double-click for the whole contact · right-click for more"
          >
            <td class="num muted">{n}</td>
            {#if general}
              <td class="mono">{@render bit(r, "time")}</td>
              <td>{@render bit(r, "band")}</td>
              <td>{@render bit(r, "mode")}</td>
              <td class="mono call">{@render bit(r, "call")}</td>
              <td title={countryTitle(r)}>
                {#if r.new_dxcc}<span class="new" title="First contact with {r.country}">NEW</span>{/if}{r.country ?? ""}
              </td>
              <td class="mono">{@render bit(r, "sent_rst")}</td>
              <td class="mono">{@render bit(r, "rcvd_rst")}</td>
              <td>{@render bit(r, "name")}</td>
              {#if showComment}<td class="muted note">{@render bit(r, "comment")}</td>{/if}
            {:else}
              <td class="mono">{@render bit(r, "time")}</td>
              <td>{@render bit(r, "band")}</td>
              <td>{@render bit(r, "mode")}</td>
              <td class="mono call">{@render bit(r, "call")}</td>
              {#if hasRework}
                <td>
                  {#if r.rework_at}
                    <Countdown at={r.rework_at} title={reworkTitle(r)} />
                  {/if}
                </td>
              {/if}
              <td class="mono">
                <span class="exch">
                  {#if hasRst}{@render bit(r, "sent_rst")}{/if}
                  {#if hasNr}{@render bit(r, "sent_nr")}{/if}
                  {#if hasExch}{@render bit(r, "sent_exch")}{/if}
                  {#if hasLoc}{@render bit(r, "sent_locator")}{/if}
                </span>
              </td>
              <td class="mono">
                <span class="exch">
                  {#if hasRst}{@render bit(r, "rcvd_rst")}{/if}
                  {#if hasNr}{@render bit(r, "rcvd_nr")}{/if}
                  {#if hasExch}{@render bit(r, "rcvd_exch")}{/if}
                  {#if hasLoc}{@render bit(r, "rcvd_locator")}{/if}
                </span>
              </td>
              {#if hasLoc}<td class="num">{r.distance_km != null ? r.distance_km.toFixed(0) : ""}</td>{/if}
              <td class="num">{points(r.points)}</td>
              <td class={s.cls} title={s.title}>{s.text}</td>
            {/if}
          </tr>
        {:else}
          <tr>
            <td colspan={columns.length} class="empty">
              {#if query && rows.length}
                No contacts match “{query}”{dated ? " between those dates" : ""}{bandOnly ? ` on ${band}` : ""}.
              {:else if (dated || bandOnly) && rows.length}
                No contacts{dated ? " between those dates" : ""}{bandOnly ? ` on ${band}` : ""}.
              {:else}
                No contacts yet. Type a callsign above and press Enter.
              {/if}
            </td>
          </tr>
        {/each}
        {#if shown.length > limit}
          <tr>
            <td colspan={columns.length} class="more">
              Showing {limit.toLocaleString()} of {shown.length.toLocaleString()} contacts.
              <button onclick={() => (limit += PAGE)}>Show {PAGE} more</button>
              <button onclick={() => (limit = shown.length)}>Show all</button>
            </td>
          </tr>
        {/if}
      </tbody>
    </table>
  </div>
</div>

{#if menu}
  <div class="menu" role="menu" bind:this={menuEl} style:left="{menu.x}px" style:top="{menu.y}px">
    <button role="menuitem" onclick={menuEdit}>Edit {menu.row.call}…</button>
    <button role="menuitem" class="danger" class:confirming={menu.confirming} onclick={menuDelete}>
      {menu.confirming ? `Delete ${menu.row.call}? Click to confirm` : `Delete ${menu.row.call}`}
    </button>
  </div>
{/if}

<style>
  .log {
    display: flex;
    flex-direction: column;
    gap: 6px;
    height: 100%;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .search input[type="search"],
  .search input[type="date"] {
    width: 14em;
  }
  .search input[type="search"] {
    text-transform: uppercase;
  }
  .band {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.85rem;
    white-space: nowrap;
  }
  .band input {
    width: auto;
  }
  .search input::placeholder {
    text-transform: none;
  }
  .count {
    font-size: 0.85rem;
    color: var(--muted);
  }
  .date {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.85rem;
    color: var(--muted);
  }
  .clear {
    font-size: 0.85rem;
    padding: 3px 8px;
  }
  /* General logs: fixed column widths so the table always fits, long text cut short. */
  table.fit {
    table-layout: fixed;
  }
  table.fit th,
  table.fit td {
    padding-left: 6px;
    padding-right: 6px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  table.fit td.more {
    white-space: normal;
  }
  .new {
    margin-right: 6px;
    padding: 0 5px;
    border: 1px solid var(--accent);
    border-radius: 8px;
    color: var(--accent);
    font-size: 0.75rem;
    font-weight: 700;
  }
  .more {
    text-align: center;
    color: var(--muted);
    padding: 10px;
  }
  .more button {
    margin-left: 8px;
  }
  .wrap {
    overflow: auto;
    flex: 1;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--panel);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--panel-2);
    text-align: left;
    font-weight: 600;
    font-size: 0.8rem;
    font-weight: 600;
    text-transform: uppercase;
    color: var(--muted);
    padding: 6px 8px;
  }
  td {
    padding: 3px 8px;
    border-top: 1px solid var(--border);
    white-space: nowrap;
  }
  tr:hover td {
    background: var(--hover);
    cursor: default;
  }
  tr.hl td,
  tr.menu-row td {
    background: var(--highlight);
  }
  tr.dim td {
    opacity: 0.55;
  }
  .num {
    text-align: right;
  }
  .call {
    font-weight: 600;
  }
  /* A flex box on the td itself drops the cell out of the table, so the received
     exchange never paints and the distance sits on the next line. */
  .exch {
    display: inline-flex;
    gap: 0.7em;
    align-items: baseline;
    vertical-align: middle;
  }
  .token {
    all: unset;
    appearance: none;
    -webkit-appearance: none;
    /* Stay on the text line. A block button, or one aligned to the middle,
       sits in its own line box and the row becomes twice as high. */
    display: inline;
    margin: 0;
    padding: 0 2px;
    border: 0;
    background: none;
    font: inherit;
    line-height: inherit;
    white-space: nowrap;
    cursor: text;
    border-radius: 3px;
  }
  td.note .token {
    display: inline-block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    vertical-align: bottom;
  }
  .token:hover,
  .token:focus-visible {
    outline: 1px solid var(--accent);
  }
  .token.empty {
    color: var(--muted);
    min-width: 1ch;
    text-align: center;
  }
  td .cell {
    font: inherit;
    color: inherit;
    background: var(--bg);
    border: 1px solid var(--accent);
    border-radius: 3px;
    padding: 0 4px;
    min-width: 4ch;
    max-width: 18ch;
  }
  td input.cell.time {
    width: 18ch;
    max-width: none;
  }
  td input.cell.wide {
    width: 100%;
    max-width: none;
  }
  .sort {
    all: unset;
    cursor: pointer;
    font: inherit;
    color: inherit;
    text-transform: inherit;
    white-space: nowrap;
  }
  .sort:hover,
  th:not([aria-sort="none"]) .sort {
    color: var(--fg);
  }
  .sort:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .arrow {
    margin-left: 4px;
    opacity: 0.8;
  }
  th[aria-sort="none"] .arrow {
    opacity: 0.4;
  }
  .muted {
    color: var(--muted);
  }
  .bad {
    color: var(--bad);
    font-weight: 600;
  }
  .warn {
    color: var(--warn);
  }
  .mult {
    color: var(--accent);
  }
  /* Only the "no contacts" cell. Empty fields use .token.empty, and must not
     pick up this padding: that made every row with a blank name or comment
     several times too tall. */
  td.empty {
    text-align: center;
    color: var(--muted);
    padding: 24px;
  }
  .menu {
    position: fixed;
    z-index: 20;
    min-width: 190px;
    display: flex;
    flex-direction: column;
    padding: 4px;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.35);
  }
  .menu button {
    all: unset;
    padding: 5px 10px;
    border-radius: 4px;
    font-size: 0.88rem;
    cursor: pointer;
    white-space: nowrap;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--hover);
  }
  .menu .danger {
    color: var(--bad);
  }
  .menu .danger.confirming {
    background: var(--bad);
    color: var(--bg);
    font-weight: 600;
  }
</style>
