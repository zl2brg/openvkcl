<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    onclose,
    children,
    footer,
    wide = false,
    movable = false,
  }: {
    title: string;
    onclose: () => void;
    children: Snippet;
    footer?: Snippet;
    wide?: boolean;
    /** Drag the title bar to move the dialog. */
    movable?: boolean;
  } = $props();

  let dx = $state(0);
  let dy = $state(0);
  // Base position is captured once, so a move does not depend on the last painted offset.
  let drag: { x: number; y: number; ox: number; oy: number; left: number; top: number; width: number } | null = null;

  function onpointerdown(e: PointerEvent) {
    if (!movable || (e.target as HTMLElement).closest("button")) return;
    const modal = (e.currentTarget as HTMLElement).parentElement;
    if (!modal) return;
    const rect = modal.getBoundingClientRect();
    drag = {
      x: e.clientX,
      y: e.clientY,
      ox: dx,
      oy: dy,
      left: rect.left - dx,
      top: rect.top - dy,
      width: rect.width,
    };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function onpointermove(e: PointerEvent) {
    if (!drag) return;
    const nx = drag.ox + e.clientX - drag.x;
    const ny = drag.oy + e.clientY - drag.y;
    const keep = 72;
    const left = Math.min(window.innerWidth - keep, Math.max(keep - drag.width, drag.left + nx));
    const top = Math.min(Math.max(0, window.innerHeight - 40), Math.max(0, drag.top + ny));
    dx = left - drag.left;
    dy = top - drag.top;
  }

  function onpointerup() {
    drag = null;
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop">
  <div
    class="modal"
    class:wide
    role="dialog"
    aria-modal="true"
    aria-label={title}
    style:transform={movable ? `translate(${dx}px, ${dy}px)` : undefined}
  >
    <!-- The title bar is the drag handle; it is not a separate control. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header
      class:drag={movable}
      title={movable ? "Drag to move" : undefined}
      onpointerdown={onpointerdown}
      onpointermove={onpointermove}
      onpointerup={onpointerup}
      onpointercancel={onpointerup}
    >
      <h2>{title}</h2>
      <button class="icon" onclick={onclose} aria-label="Close">×</button>
    </header>
    <div class="body">
      {@render children()}
    </div>
    {#if footer}
      <footer>{@render footer()}</footer>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.55);
    display: grid;
    place-items: center;
    z-index: 10;
  }
  .modal {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    width: min(560px, 94vw);
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    box-shadow: 0 10px 40px rgb(0 0 0 / 0.5);
  }
  .modal.wide {
    width: min(900px, 94vw);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-bottom: 1px solid var(--border);
  }
  header.drag {
    cursor: grab;
    user-select: none;
  }
  header.drag:active {
    cursor: grabbing;
  }
  header.drag button {
    cursor: pointer;
  }
  h2 {
    margin: 0;
    font-size: 1.05rem;
  }
  .body {
    padding: 16px;
    overflow: auto;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--border);
  }
</style>
