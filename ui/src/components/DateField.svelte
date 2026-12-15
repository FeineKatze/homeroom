<!-- A date typed in, or picked from a small calendar. The web view's own date
     field cannot be made to look like the fields beside it. -->
<script lang="ts">
  import { onBack } from "../platform/back";
  import { i18n } from "../i18n/index.svelte";
  import { untrack } from "svelte";

  import { weekOrder } from "../calendar";
  import { calendar } from "../calendarSettings.svelte";
  import { datePlaceholder, readDate, showDate } from "../format";
  import { layout } from "../layout.svelte";
  import { lineUpRight } from "../popover";

  let {
    value = $bindable(),
    label,
    onchange,
  }: {
    /** `YYYY-MM-DD`, empty, or what was typed if that is no date. */
    value: string;
    label: string;
    onchange?: () => void;
  } = $props();

  let text = $state("");
  let open = $state(false);
  // On a phone the picker is a sheet, and the back button closes it first.
  $effect(() => {
    if (open && layout.phone) return onBack(() => (open = false));
  });
  /** Lined up with the right side of the field, where the left does not fit. */
  let alignRight = $state(false);
  /** The first of the month the calendar shows. */
  let month = $state(new Date());
  let root = $state<HTMLElement>();

  // Takes over a value set from outside without rewriting what is being typed.
  $effect(() => {
    const now = value;
    untrack(() => {
      if ((readDate(text) ?? text) !== now) text = showDate(now);
    });
  });

  // Written anew when another date format is chosen.
  $effect(() => {
    void i18n.dates;
    text = showDate(untrack(() => value));
  });

  const iso = (date: Date) => date.toLocaleDateString("sv");
  const title = $derived(month.toLocaleDateString(i18n.id, { month: "long", year: "numeric" }));
  /** Six weeks from the start of the week that has the first. */
  const days = $derived.by(() => {
    const [y, m] = [month.getFullYear(), month.getMonth()];
    const lead = (new Date(y, m, 1).getDay() - calendar.weekStart + 7) % 7;
    return Array.from({ length: 42 }, (_, i) => new Date(y, m, 1 - lead + i));
  });

  function show() {
    const picked = readDate(text);
    const at = picked ? new Date(`${picked}T00:00`) : new Date();
    month = new Date(at.getFullYear(), at.getMonth(), 1);
    alignRight = lineUpRight(root!, 17);
    open = true;
  }

  function move(by: number) {
    month = new Date(month.getFullYear(), month.getMonth() + by, 1);
  }

  function pick(next: string) {
    value = next;
    text = showDate(next);
    open = false;
    onchange?.();
  }

  function elsewhere(event: Event) {
    if (open && !root?.contains(event.target as Node)) open = false;
  }
</script>

<svelte:document
  onpointerdown={elsewhere}
  onfocusin={elsewhere}
  onkeydown={(e) => e.key === "Escape" && (open = false)}
/>

<div class="date" bind:this={root}>
  <input
    bind:value={text}
    aria-label={label}
    placeholder={datePlaceholder()}
    onclick={show}
    inputmode={layout.phone ? "none" : undefined}
    oninput={() => (value = readDate(text) ?? text)}
    onchange={() => {
      text = showDate(value);
      onchange?.();
    }}
  />
  {#if open}
    <div class="calendar" class:right={alignRight} class:sheet={layout.phone}>
      <div class="month">
        <button type="button" aria-label={i18n.t.date.previousMonth} onclick={() => move(-1)}>&lt;</button>
        <span>{title}</span>
        <button type="button" aria-label={i18n.t.date.nextMonth} onclick={() => move(1)}>&gt;</button>
      </div>
      <div class="days">
        {#each weekOrder(calendar.weekStart) as day (day)}
          <span class="muted">{i18n.t.calendar.weekdays[day]!.slice(0, 2)}</span>
        {/each}
        {#each days as day (day.getTime())}
          <button
            type="button"
            aria-label={showDate(iso(day))}
            aria-pressed={iso(day) === value}
            class:other={day.getMonth() !== month.getMonth()}
            class:today={iso(day) === iso(new Date())}
            onclick={() => pick(iso(day))}>{day.getDate()}</button
          >
        {/each}
      </div>
      <button type="button" onclick={() => pick("")}>{i18n.t.date.none}</button>
    </div>
  {/if}
</div>

<style>
  .date {
    position: relative;
    flex: 1;
    min-width: 8em;
  }
  input {
    width: 100%;
  }
  .calendar {
    position: absolute;
    z-index: 5;
    top: calc(100% + var(--space-1));
    left: 0;
    width: 17rem;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
    background: var(--color-bg);
  }
  .calendar.right {
    left: auto;
    right: 0;
  }
  /* On a phone the choices rise from the bottom of the screen. */
  .calendar.sheet {
    position: fixed;
    top: auto;
    left: 0;
    right: 0;
    bottom: 0;
    width: auto;
    max-height: 85dvh;
    overflow-y: auto;
    padding-bottom: calc(var(--space-4) + var(--safe-bottom));
    border-width: 1px 0 0;
    border-radius: var(--radius-2) var(--radius-2) 0 0;
  }
  .month {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .days {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 2px;
    text-align: center;
  }
  .days button {
    padding: var(--space-1) 0;
    border-color: transparent;
    background: none;
  }
  .days button:hover {
    background: var(--color-hover);
  }
  .days .other {
    color: var(--color-muted);
  }
  .days .today {
    border-color: var(--color-border);
    font-weight: 600;
  }
  .days button[aria-pressed="true"] {
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
</style>
