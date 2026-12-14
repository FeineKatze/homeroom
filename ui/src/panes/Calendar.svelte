<!-- A month of tasks and events, arranged as in Layout.png. A click on one
     opens it for editing. -->
<script lang="ts">
  import { api, type Item, type ItemPage } from "../api";
  import { entry, isLight, isoDay, layoutWeek, monthWeeks, weekOrder, type Entry, type Segment } from "../calendar";
  import { calendar } from "../calendarSettings.svelte";
  import MonthPicker from "../components/MonthPicker.svelte";
  import { showDate } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { addOn, app, edit, view } from "../state.svelte";

  const PAGE = 500;
  const firstOf = (date: Date) => new Date(date.getFullYear(), date.getMonth(), 1);

  let month = $state(firstOf(new Date()));
  let picking = $state(false);
  let picker = $state<HTMLElement>();
  let entries = $state<Entry[]>([]);

  const weeks = $derived(monthWeeks(month, calendar.weekStart));
  const today = $derived.by(() => {
    void app.tasks; // Read anew on every reload, also past midnight.
    return isoDay(new Date());
  });
  const title = $derived(month.toLocaleDateString(i18n.id, { month: "long" }));
  const otherYear = $derived(month.getFullYear() === new Date().getFullYear() ? "" : month.getFullYear());

  async function all(page: (offset: number) => Promise<ItemPage>): Promise<Item[]> {
    const items: Item[] = [];
    for (;;) {
      const next = await page(items.length);
      items.push(...next.items);
      if (!next.items.length || items.length >= next.total) return items;
    }
  }

  let latest = 0;
  async function read(from: string, to: string) {
    const mine = ++latest;
    try {
      const [tasks, events] = await Promise.all([
        all((offset) => api.commands.listTasks(isoDay(new Date()), from, to, "all", offset, PAGE)),
        all((offset) => api.commands.listEvents(from, to, offset, PAGE)),
      ]);
      // Another month may have been chosen meanwhile.
      if (mine !== latest) return;
      entries = [
        ...tasks.map((item) => entry("task", item)),
        ...events.map((item) => entry("event", item)),
      ].filter((e) => e !== undefined);
    } catch {
      // The reload that is shown across the top says what is wrong.
    }
  }

  $effect(() => {
    // Every reload brings new lists, which is when to read the month again.
    void [app.tasks, app.events];
    void read(isoDay(weeks[0]![0]!), isoDay(weeks.at(-1)![6]!));
  });

  function move(by: number) {
    month = new Date(month.getFullYear(), month.getMonth() + by, 1);
  }

  function elsewhere(event: Event) {
    if (picking && !picker?.contains(event.target as Node)) picking = false;
  }

  const label = (s: Segment) => {
    const { entry: e } = s;
    const days = e.from === e.to ? showDate(e.from) : `${showDate(e.from)} – ${showDate(e.to)}`;
    return [e.item.title, days, e.time].filter(Boolean).join(", ");
  };

  const rows = (segments: Segment[]) => {
    const lanes = Math.max(0, ...segments.map((s) => s.lane + 1));
    return `auto ${"auto ".repeat(lanes)}minmax(18px, 1fr)`;
  };
</script>

<svelte:document
  onpointerdown={elsewhere}
  onfocusin={elsewhere}
  onkeydown={(e) => e.key === "Escape" && (picking = false)}
/>

<div class="calendar">
  <header>
    <button aria-label={i18n.t.date.previousMonth} onclick={() => move(-1)}>&lt;</button>
    <div class="title">
      <h2 aria-live="polite">{title} {otherYear}</h2>
      <div class="choose" bind:this={picker}>
      <button aria-label={i18n.t.calendar.choose} aria-expanded={picking} onclick={() => (picking = !picking)}>▾</button>
      {#if picking}
        <div class="popup" role="group" aria-label={i18n.t.calendar.choose}>
          <MonthPicker
            {month}
            onpick={(next) => {
              month = next;
              picking = false;
            }}
          />
        </div>
      {/if}
      </div>
    </div>
    <button onclick={() => (month = firstOf(new Date()))}>{i18n.t.calendar.today}</button>
    <button aria-label={i18n.t.date.nextMonth} onclick={() => move(1)}>&gt;</button>
  </header>

  <div class="weekdays">
    {#each weekOrder(calendar.weekStart) as day (day)}
      <span class:sunday={day === 0}>{i18n.t.calendar.weekdays[day]}</span>
    {/each}
  </div>

  {#each weeks as week (isoDay(week[0]!))}
    {@const segments = layoutWeek(week, entries)}
    <div class="week" style:grid-template-rows={rows(segments)}>
      {#each week as day, column (column)}
        {@const outside = day.getMonth() !== month.getMonth()}
        <div class="day" class:outside style:grid-column={column + 1}></div>
        <span
          class="number"
          class:outside
          class:sunday={day.getDay() === 0}
          class:today={isoDay(day) === today}
          style:grid-column={column + 1}>{day.getDate()}</span
        >
        <button
          class="add"
          style:grid-column={column + 1}
          aria-label={i18n.t.calendar.addOn(showDate(isoDay(day)))}
          title={i18n.t.calendar.addOn(showDate(isoDay(day)))}
          onclick={() => addOn(isoDay(day))}>+</button
        >
      {/each}
      {#each segments as s (`${s.entry.kind}/${s.entry.item.id}/${s.entry.item.date}`)}
        {@const e = s.entry}
        <button
          class="entry {e.style}"
          class:light={isLight(e.item.color)}
          class:before={s.before}
          class:after={s.after}
          class:done={e.item.done}
          class:faded={e.style !== "strip" && week[s.column]!.getMonth() !== month.getMonth()}
          class:open={view.editing?.item.id === e.item.id && view.editing.item.date === e.item.date}
          style:--item={e.item.color}
          style:grid-column="{s.column + 1} / span {s.span}"
          style:grid-row={s.lane + 2}
          aria-label={label(s)}
          title={label(s)}
          onclick={() => edit(e.kind, e.item)}
        >
          {#if e.kind === "task"}<span aria-hidden="true">{e.item.done ? "☑" : "☐"}</span>{/if}
          {#if e.time && !s.before}<span class="time">{e.time}</span>{/if}
          <span class="text">{e.item.title}</span>
        </button>
      {/each}
    </div>
  {/each}
</div>

<style>
  .calendar {
    display: flex;
    flex-direction: column;
    min-height: 100%;
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2);
  }
  .title {
    flex: 1;
    display: flex;
    justify-content: center;
    align-items: center;
    gap: var(--space-2);
    /* Room for "Today", so that the name sits in the middle. */
    padding-left: 4rem;
  }
  .choose {
    position: relative;
  }
  .choose > button {
    padding-block: 0;
  }
  .popup {
    position: absolute;
    z-index: 5;
    top: calc(100% + var(--space-1));
    left: 50%;
    translate: -50%;
    width: 14rem;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
    background: var(--color-bg);
  }
  .weekdays,
  .week {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
  }
  .weekdays span:not(:last-child) {
    border-right: 1px solid var(--color-border);
  }
  .weekdays {
    border-block: 1px solid var(--color-border);
    text-align: center;
  }
  .week {
    flex: 1 0 4.5rem;
    row-gap: 2px;
    border-bottom: 1px solid var(--color-border);
  }
  .day {
    grid-row: 1 / -1;
    border-right: 1px solid var(--color-border);
  }
  .day:nth-of-type(7) {
    border-right: 0;
  }
  .day.outside {
    background: var(--color-surface);
  }
  .number {
    grid-row: 1;
    justify-self: start;
    min-width: 1.6em;
    margin: 2px var(--space-1) 0;
    border-radius: var(--radius-1);
    text-align: center;
  }
  .sunday {
    color: var(--color-sunday);
  }
  .number.outside {
    color: var(--color-muted);
  }
  .number.sunday.outside {
    color: var(--color-sunday);
    opacity: 0.55;
  }
  .number.today {
    background: var(--color-accent);
    color: var(--color-on-accent);
    font-weight: 600;
  }
  .add {
    grid-row: -2 / -1;
    align-self: end;
    justify-self: end;
    width: 17px;
    margin: 1px 2px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-muted);
    line-height: 16px;
  }
  .entry {
    display: flex;
    gap: var(--space-1);
    min-width: 0;
    margin-inline: 2px;
    padding: 0 var(--space-1);
    border: 1px solid var(--item);
    border-radius: var(--radius-1);
    font-size: 0.85em;
    line-height: 17px;
    white-space: nowrap;
    overflow: hidden;
    text-align: left;
  }
  /* A whole day, or several: filled. */
  .full,
  .strip,
  .full:hover:not(:disabled),
  .strip:hover:not(:disabled) {
    background: var(--item);
    color: var(--color-item-text);
  }
  .full.light,
  .strip.light {
    color: var(--color-item-text-on-light);
  }
  /* A time in one day: outlined, heavier on the left. */
  .timed {
    border-left-width: 4px;
    background: var(--color-bg);
  }
  .timed:hover:not(:disabled) {
    border-color: var(--item);
  }
  .entry:hover:not(:disabled) {
    border-color: var(--color-text);
  }
  .before {
    margin-left: 0;
    border-left: 0;
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
  }
  .after {
    margin-right: 0;
    border-right: 0;
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }
  .open {
    outline: 2px solid var(--color-accent);
  }
  .faded {
    opacity: 0.55;
  }
  .done .text {
    text-decoration: line-through;
  }
  .done {
    opacity: 0.6;
  }
  .text {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
