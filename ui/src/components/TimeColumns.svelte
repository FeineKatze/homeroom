<!-- Hours and minutes side by side, turned like wheels: by the arrows, the
     scroll wheel, dragging, or the arrow keys. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { pad, turn } from "../timePick";

  let { hour, minute, onchange }: { hour: number; minute: number; onchange: (hour: number, minute: number) => void } =
    $props();

  /** How far a drag goes for one step. */
  const DRAG_PX = 24;

  const columns = $derived([
    { name: i18n.t.time.hours, value: hour, step: 1, size: 24, set: (v: number) => onchange(v, minute) },
    { name: i18n.t.time.minutes, value: minute, step: 5, size: 60, set: (v: number) => onchange(hour, v) },
  ]);
  type Column = (typeof columns)[number];

  let dragged: { column: number; y: number } | undefined;
  /** Scrolling on a touchpad comes in small parts. */
  let scrolled = 0;

  const move = (column: Column, steps: number) => column.set(turn(column.value, steps, column.step, column.size));

  function wheel(event: WheelEvent, column: Column) {
    event.preventDefault();
    // A mouse notch is about 100, or 3 where it counts lines.
    scrolled += event.deltaMode === 1 ? event.deltaY * 33 : event.deltaY;
    const steps = Math.trunc(scrolled / 50);
    if (!steps) return;
    scrolled = 0;
    move(column, Math.sign(steps));
  }

  function down(event: PointerEvent, index: number) {
    // The buttons are for clicking.
    if ((event.target as Element).closest("button")) return;
    event.preventDefault();
    (event.currentTarget as Element).setPointerCapture?.(event.pointerId);
    dragged = { column: index, y: event.clientY };
  }

  function drag(event: PointerEvent, column: Column, index: number) {
    if (dragged?.column !== index) return;
    // Upwards brings the next one, as on a wheel.
    const steps = Math.trunc((dragged.y - event.clientY) / DRAG_PX);
    if (!steps) return;
    dragged.y -= steps * DRAG_PX;
    move(column, steps);
  }

  function key(event: KeyboardEvent, column: Column) {
    const steps = { ArrowUp: 1, ArrowDown: -1 }[event.key];
    if (!steps) return;
    event.preventDefault();
    move(column, steps);
  }
</script>

<div class="columns">
  {#each columns as column, index (index)}
    {@const previous = turn(column.value, -1, column.step, column.size)}
    {@const next = turn(column.value, 1, column.step, column.size)}
    {#if index}<span class="colon">:</span>{/if}
    <div
      class="column"
      role="spinbutton"
      tabindex="0"
      aria-label={column.name}
      aria-valuenow={column.value}
      aria-valuetext={pad(column.value)}
      onwheel={(e) => wheel(e, column)}
      onpointerdown={(e) => down(e, index)}
      onpointermove={(e) => drag(e, column, index)}
      onpointerup={() => (dragged = undefined)}
      onpointercancel={() => (dragged = undefined)}
      onkeydown={(e) => key(e, column)}
    >
      <button type="button" tabindex="-1" aria-label={i18n.t.time.more(column.name)} onclick={() => move(column, 1)}>
        ▲
      </button>
      <span class="other">{pad(previous)}</span>
      <span class="value">{pad(column.value)}</span>
      <span class="other">{pad(next)}</span>
      <button type="button" tabindex="-1" aria-label={i18n.t.time.less(column.name)} onclick={() => move(column, -1)}>
        ▼
      </button>
    </div>
  {/each}
</div>

<style>
  .columns {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
  }
  .column {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    width: 4.5rem;
    cursor: ns-resize;
    user-select: none;
    touch-action: none;
  }
  button {
    width: 100%;
  }
  .value {
    width: 100%;
    border-radius: var(--radius-1);
    background: var(--color-surface);
    text-align: center;
    font-size: 1.8rem;
  }
  .other {
    color: var(--color-muted);
  }
  .colon {
    font-size: 1.8rem;
  }
</style>
