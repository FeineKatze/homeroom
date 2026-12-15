<!-- A clock face: the hour first, then the minute. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { INNER, onClock, OUTER, pad, turn } from "../timePick";

  let { hour, minute, onchange }: { hour: number; minute: number; onchange: (hour: number, minute: number) => void } =
    $props();

  let hand = $state<"hour" | "minute">("hour");
  /** Set while the pointer is down; `moved` once it has been dragged. */
  let pressed: { moved: boolean } | undefined;

  const RADIUS = 100;
  /** A place on a ring, `part` of the way around from the top. */
  function place(part: number, ring: number) {
    const angle = part * 2 * Math.PI;
    return { x: Math.sin(angle) * ring * RADIUS, y: -Math.cos(angle) * ring * RADIUS };
  }

  const numbers = $derived(
    hand === "hour"
      ? Array.from({ length: 24 }, (_, value) => ({
          value,
          inner: value >= 12,
          ...place((value % 12) / 12, value < 12 ? OUTER : INNER),
        }))
      : Array.from({ length: 12 }, (_, i) => ({ value: i * 5, inner: false, ...place(i / 12, OUTER) })),
  );
  const value = $derived(hand === "hour" ? hour : minute);
  const tip = $derived(
    hand === "hour" ? place((hour % 12) / 12, hour < 12 ? OUTER : INNER) : place(minute / 60, OUTER),
  );

  function set(next: number) {
    if (hand === "hour") onchange(next, minute);
    else onchange(hour, next);
  }

  function point(event: PointerEvent) {
    const face = (event.currentTarget as Element).getBoundingClientRect();
    const radius = face.width / 2;
    if (!radius) return;
    const x = (event.clientX - face.left - radius) / radius;
    const y = (event.clientY - face.top - radius) / radius;
    // A click goes to fives; dragging reaches every minute.
    set(onClock(x, y, hand, !!pressed?.moved));
  }

  function down(event: PointerEvent) {
    event.preventDefault();
    (event.currentTarget as Element).setPointerCapture?.(event.pointerId);
    pressed = { moved: false };
    point(event);
  }

  function drag(event: PointerEvent) {
    if (!pressed) return;
    pressed.moved = true;
    point(event);
  }

  function up() {
    if (!pressed) return;
    pressed = undefined;
    if (hand === "hour") hand = "minute";
  }

  function key(event: KeyboardEvent) {
    const steps = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[event.key];
    if (!steps) return;
    event.preventDefault();
    set(turn(value, steps, 1, hand === "hour" ? 24 : 60));
  }
</script>

<div class="shown">
  <button type="button" aria-label={i18n.t.time.hours} aria-pressed={hand === "hour"} onclick={() => (hand = "hour")}>
    {pad(hour)}
  </button>
  <span>:</span>
  <button
    type="button"
    aria-label={i18n.t.time.minutes}
    aria-pressed={hand === "minute"}
    onclick={() => (hand = "minute")}
  >
    {pad(minute)}
  </button>
</div>

<svg
  viewBox="-100 -100 200 200"
  role="slider"
  tabindex="0"
  aria-label={i18n.t.time.clock}
  aria-valuemin="0"
  aria-valuemax={hand === "hour" ? 23 : 59}
  aria-valuenow={value}
  onpointerdown={down}
  onpointermove={drag}
  onpointerup={up}
  onpointercancel={() => (pressed = undefined)}
  onkeydown={key}
>
  <circle class="face" r={RADIUS} />
  <line x2={tip.x} y2={tip.y} />
  <circle class="pin" r="3" />
  <circle class="knob" cx={tip.x} cy={tip.y} r="13" />
  {#each numbers as n (n.value)}
    <text class:inner={n.inner} class:chosen={n.value === value} x={n.x} y={n.y}>{pad(n.value)}</text>
  {/each}
</svg>

<style>
  .shown {
    user-select: none;
    -webkit-user-select: none;
    display: flex;
    justify-content: center;
    align-items: center;
    font-size: 1.8rem;
  }
  .shown button {
    border-color: transparent;
    background: none;
    padding: 0 var(--space-2);
  }
  .shown button[aria-pressed="true"] {
    background: var(--color-surface);
    color: var(--color-accent);
  }
  svg {
    width: 100%;
    cursor: pointer;
    user-select: none;
    -webkit-user-select: none;
    touch-action: none;
  }
  .face {
    fill: var(--color-surface);
  }
  line {
    stroke: var(--color-accent);
    stroke-width: 1.5;
  }
  .pin,
  .knob {
    fill: var(--color-accent);
  }
  text {
    fill: var(--color-text);
    font-size: 13px;
    text-anchor: middle;
    dominant-baseline: central;
    pointer-events: none;
  }
  .inner {
    fill: var(--color-muted);
    font-size: 11px;
  }
  .chosen {
    fill: var(--color-on-accent);
  }
</style>
