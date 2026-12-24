<!-- A month of tasks and events, arranged as in Layout.png. A click on one
     opens it for editing. -->
<script lang="ts">
  import { api, type Item, type ItemPage } from "../api";
  import { entry, isLight, isoDay, layoutWeek, monthWeeks, weekOrder, type Entry, type Segment } from "../calendar";
  import { calendar } from "../calendarSettings.svelte";
  import CalendarImport from "../components/CalendarImport.svelte";
  import Icon from "../components/Icon.svelte";
  import ItemRow from "../components/ItemRow.svelte";
  import MonthPicker from "../components/MonthPicker.svelte";
  import { showDate } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { onBack } from "../platform/back";
  import { dragX, dragY, swipe } from "../swipe";
  import { layout } from "../layout.svelte";
  import { addOn, app, edit, view, isShown } from "../state.svelte";

  const PAGE = 500;
  const firstOf = (date: Date) => new Date(date.getFullYear(), date.getMonth(), 1);

  let month = $state(firstOf(new Date()));
  let picking = $state(false);
  let importing = $state(false);
  $effect(() => {
    if (layout.phone && picking) return onBack(() => (picking = false));
  });
  let picker = $state<HTMLElement>();
  let entries = $state<Entry[]>([]);
  /** Each month remembers its own selected day, so that moving between months
      does not move it: `YYYY-MM` to a day. Until chosen: today, or the 1st. */
  let picked = $state<Record<string, string>>({});
  const monthKey = (date: Date) => isoDay(date).slice(0, 7);
  const selectedIn = (m: Date) => picked[monthKey(m)] ?? (monthKey(m) === monthKey(new Date()) ? isoDay(new Date()) : isoDay(firstOf(m)));
  /** The day whose list is shown below the month, on a phone. */
  const selected = $derived(selectedIn(month));
  /** On a phone: the month fills the screen (entries as text), or is pulled up
      to make room for the day's list (entries as bars). */
  let split = $state(false);
  /** While the month is pulled up or down by a finger: how much of the way
      it has gone, from -1 to 1 (up is positive), and whether it is being. */
  let pull = $state(0);
  let pulling = $state(false);
  /** Coming to rest, which takes a moment. */
  let easing = $state(false);
  let root = $state<HTMLElement>();
  /** How much of the way up the list is: 0 when pushed down, 1 when out. */
  const open = $derived(pulling ? Math.min(1, Math.max(0, (split ? 1 : 0) + pull)) : split ? 1 : 0);
  /** Entries are bars once the list is well on its way. */
  const compact = $derived(open > 0.25);
  /** The list's share of the screen. */
  const SHARE = 0.46;

  /** Pull the list up or push it down, coming to rest in a moment. */
  function setSplit(up: boolean) {
    easing = true;
    split = up;
    setTimeout(() => (easing = false), 220);
  }

  function pullMove(by: number) {
    easing = false;
    const room = (root?.clientHeight || 1) * SHARE;
    pulling = true;
    pull = -by / room;
  }

  function pullEnd(by: number, speed: number) {
    pullMove(by);
    const now = open;
    // Flicked, or more than half way: on to the other side.
    const target = Math.abs(speed) > 0.5 ? speed < 0 : now > 0.5;
    setSplit(target);
    pulling = false;
    pull = 0;
  }

  // Back (button or gesture) puts the pulled up month down again, before it leaves the app.
  $effect(() => {
    if (layout.phone && split && isShown("calendar")) return onBack(() => setSplit(false));
  });

  /** Where the months are dragged to, in pixels, and whether they are coming to rest. */
  let dx = $state(0);
  let settling = $state(false);
  let track = $state<HTMLElement>();

  function dragMove(by: number) {
    if (!settling) dx = by;
  }

  function dragEnd(by: number, speed: number) {
    if (settling) return;
    const width = track?.clientWidth || 1;
    // Far enough, or flicked: the next month (or the one before). Else back.
    const go = Math.abs(by) > width / 3 || Math.abs(speed) > 0.5 ? (by < 0 ? 1 : -1) : 0;
    settling = true;
    dx = -go * width;
    setTimeout(() => {
      // The new month takes the middle, and the strip goes back without moving.
      settling = false;
      if (go) move(go);
      dx = 0;
    }, 220);
  }

  /** The month before and after are drawn too on a phone, to be dragged in. */
  const range = $derived.by(() => {
    const by = layout.phone ? 1 : 0;
    const first = monthWeeks(new Date(month.getFullYear(), month.getMonth() - by, 1), calendar.weekStart);
    const last = monthWeeks(new Date(month.getFullYear(), month.getMonth() + by, 1), calendar.weekStart);
    return [isoDay(first[0]![0]!), isoDay(last.at(-1)![6]!)] as const;
  });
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
    void read(range[0], range[1]);
  });

  function show(next: Date) {
    month = firstOf(next);
  }

  function move(by: number) {
    show(new Date(month.getFullYear(), month.getMonth() + by, 1));
  }

  /** A day chosen on a phone; one of the month before or after brings its month. */
  function choose(day: Date) {
    picked[monthKey(day)] = isoDay(day);
    month = firstOf(day);
  }

  /** A tap: an empty day opens Add, if that is wanted; else the day's list. */
  function tap(day: Date) {
    choose(day);
    if (!onDay(isoDay(day)).length && calendar.tapAdds) addOn(isoDay(day));
    else setSplit(true);
  }

  function step(days: number) {
    const at = new Date(`${selected}T00:00`);
    choose(new Date(at.getFullYear(), at.getMonth(), at.getDate() + days));
  }

  const onDay = (iso: string) => entries.filter((e) => e.from <= iso && iso <= e.to);
  const dayEntries = $derived(onDay(selected));
  const selectedDate = $derived(new Date(`${selected}T00:00`));

  function elsewhere(event: Event) {
    if (picking && !picker?.contains(event.target as Node)) picking = false;
  }

  const label = (s: Segment) => {
    const { entry: e } = s;
    const days = e.from === e.to ? showDate(e.from) : `${showDate(e.from)} – ${showDate(e.to)}`;
    return [e.item.title, days, e.time].filter(Boolean).join(", ");
  };

  const rows = (segments: Segment[]) => {
    const count = Math.max(0, ...segments.map((s) => s.lane + 1));
    return `auto ${"auto ".repeat(count)}minmax(${layout.phone ? 2 : 18}px, 1fr)`;
  };
</script>

<svelte:document
  onpointerdown={elsewhere}
  onfocusin={elsewhere}
  onkeydown={(e) => e.key === "Escape" && (picking = false)}
/>

{#snippet monthView(m: Date)}
  {@const shown = monthWeeks(m, calendar.weekStart)}
  {@const cap = layout.phone ? (compact ? 3 : shown.length > 5 ? 2 : 3) : Infinity}
  {#each shown as week (isoDay(week[0]!))}
    {@const segments = layoutWeek(week, entries).filter((s) => !layout.phone || s.lane < cap)}
    <div class="week" style:grid-template-rows={rows(segments)}>
      {#each week as day, column (column)}
        {@const outside = day.getMonth() !== m.getMonth()}
        {#if layout.phone}
          {@const iso = isoDay(day)}
          {@const marked = !outside && iso === selectedIn(m)}
          <button
            class="day pick"
            class:outside
            class:selected={marked}
            style:grid-column={column + 1}
            aria-label={i18n.t.calendar.dayLabel(showDate(iso), onDay(iso).length)}
            aria-pressed={marked}
            onclick={() => tap(day)}
          ></button>
        {:else}
          <div class="day" class:outside style:grid-column={column + 1}></div>
        {/if}
        <span
          class="number"
          class:outside
          class:sunday={day.getDay() === 0}
          class:today={isoDay(day) === today}
          style:grid-column={column + 1}>{day.getDate()}</span
        >
        {#if !layout.phone}
          <button
            class="add"
            style:grid-column={column + 1}
            aria-label={i18n.t.calendar.addOn(showDate(isoDay(day)))}
            title={i18n.t.calendar.addOn(showDate(isoDay(day)))}
            onclick={() => addOn(isoDay(day))}>+</button
          >
        {/if}
      {/each}
      {#each segments as s (`${s.entry.kind}/${s.entry.item.id}/${s.entry.item.date}`)}
        {@const e = s.entry}
        <svelte:element
          this={layout.phone ? "span" : "button"}
          class="entry {e.style}"
          class:bar={layout.phone && compact}
          class:light={isLight(e.item.color)}
          class:before={s.before}
          class:after={s.after}
          class:done={e.item.done}
          class:faded={e.style !== "strip" && week[s.column]!.getMonth() !== m.getMonth()}
          class:open={view.editing?.item.id === e.item.id && view.editing.item.date === e.item.date}
          style:--item={e.item.color}
          style:grid-column="{s.column + 1} / span {s.span}"
          style:grid-row={s.lane + 2}
          aria-hidden={layout.phone || undefined}
          aria-label={layout.phone ? undefined : label(s)}
          title={layout.phone ? undefined : label(s)}
          onclick={layout.phone ? undefined : () => edit(e.kind, e.item)}
        >
          {#if e.time && !s.before}<span class="time">{e.time}</span>{/if}
          <span class="text">{e.item.title}</span>
        </svelte:element>
      {/each}
    </div>
  {/each}
{/snippet}

<div class="calendar" class:phone={layout.phone} bind:this={root}>
  <header>
    <button aria-label={i18n.t.date.previousMonth} onclick={() => move(-1)}>&lt;</button>
    {#if layout.phone}
      <!-- The name of the month is what opens the choice of month. -->
      <div class="title" bind:this={picker}>
        <button class="name" aria-label={i18n.t.calendar.choose} aria-expanded={picking} onclick={() => (picking = !picking)}>
          {title} {otherYear}
        </button>
        {#if picking}
          <div class="popup" role="group" aria-label={i18n.t.calendar.choose}>
            <MonthPicker
              {month}
              onpick={(next) => {
                show(next);
                picking = false;
              }}
            />
          </div>
        {/if}
      </div>
    {:else}
    <div class="title">
      <h2 aria-live="polite">{title} {otherYear}</h2>
      <div class="choose" bind:this={picker}>
      <button aria-label={i18n.t.calendar.choose} aria-expanded={picking} onclick={() => (picking = !picking)}>▾</button>
      {#if picking}
        <div class="popup" role="group" aria-label={i18n.t.calendar.choose}>
          <MonthPicker
            {month}
            onpick={(next) => {
              show(next);
              picking = false;
            }}
          />
        </div>
      {/if}
      </div>
    </div>
    {/if}
    <button class="today" onclick={() => choose(new Date())}>{i18n.t.calendar.today}</button>
    <button aria-label={i18n.t.calendarImport.title} title={i18n.t.calendarImport.title} onclick={() => (importing = true)}>
      {#if layout.phone}<Icon name="import" size="1.3em" />{:else}{i18n.t.calendarImport.open}{/if}
    </button>
    <button aria-label={i18n.t.date.nextMonth} onclick={() => move(1)}>&gt;</button>
  </header>

  <div class="weekdays">
    {#each weekOrder(calendar.weekStart) as day (day)}
      <span class:sunday={day === 0}>{i18n.t.calendar.weekdays[day]}</span>
    {/each}
  </div>

  <!-- Swiping sideways changes the month; swiping up pulls the month up. -->
<!-- Up and down pulls the month up or puts it back; sideways drags the months
     along with the finger, and the one with more of the screen is shown. -->
<div
  class="weeks"
  use:dragX={layout.phone ? { move: dragMove, end: dragEnd } : undefined}
  use:dragY={layout.phone ? { move: pullMove, end: pullEnd } : undefined}
>
  {#if layout.phone}
    <div class="track" class:settling style:--dx="{dx}px" bind:this={track}>
      {#each [-1, 0, 1] as by (by)}
        <div class="panel" inert={by !== 0} aria-hidden={by !== 0 || undefined}>
          {@render monthView(new Date(month.getFullYear(), month.getMonth() + by, 1))}
        </div>
      {/each}
    </div>
  {:else}
    {@render monthView(month)}
  {/if}
</div>

  {#if layout.phone}
    {@const heading = selectedDate.toLocaleDateString(i18n.id, { weekday: "long", day: "numeric", month: "long" })}
    <!-- Out of reach while pushed down. Swiping sideways changes the day. -->
    <section
      class="selected-day"
      class:easing
      style:--open={open}
      inert={!split}
      aria-hidden={!split}
      aria-label={heading}
      use:swipe={{ left: () => step(1), right: () => step(-1) }}
    >
      <div class="head" use:dragY={{ move: pullMove, end: pullEnd }}>
        <span class="grip" aria-hidden="true"></span>
        <h2>{heading}</h2>
      </div>
      <div class="list">
        {#if dayEntries.length}
          <ul>
            {#each dayEntries as e (`${e.kind}/${e.item.id}/${e.item.date}`)}
              <ItemRow item={e.item} kind={e.kind} />
            {/each}
          </ul>
        {:else}
          <p class="muted">{i18n.t.calendar.nothingOn}</p>
        {/if}
        <button class="add-day" onclick={() => addOn(selected)}>{i18n.t.calendar.addOn(showDate(selected))}</button>
      </div>
    </section>
  {/if}
</div>

{#if importing}
  <CalendarImport onclose={() => (importing = false)} />
{/if}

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
    /* Room for "Today" and "Import", so that the name sits in the middle. */
    padding-left: 8.5rem;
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

  .weeks {
    flex: 1;
    display: flex;
    flex-direction: column;
  }

  /* On a phone the month fills the screen, and the list of a day rises from
     below when it is pulled up. */
  .phone {
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }
  .phone header {
    gap: var(--space-1);
  }
  .phone header button {
    display: flex;
    justify-content: center;
    align-items: center;
    flex: none;
    min-width: 2.75rem;
    min-height: 2.75rem;
    white-space: nowrap;
  }
  .phone .title {
    position: relative;
    flex: 1;
    min-width: 0;
    padding-left: 0;
  }
  .phone .name {
    width: 100%;
    border-color: transparent;
    background: none;
    font-size: 1.3rem;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .phone .weeks {
    min-height: 0;
    overflow: hidden;
    /* Sideways and up are swipes; nothing in here scrolls. */
    touch-action: none;
  }
  .track {
    flex: 1;
    min-height: 0;
    display: flex;
    transform: translateX(calc(-100% + var(--dx)));
  }
  .track.settling {
    transition: transform 0.2s ease-out;
  }
  .panel {
    flex: 0 0 100%;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .phone .week {
    flex: 1 1 0;
    min-height: 0;
    overflow: hidden;
  }
  .pick {
    grid-row: 1 / -1;
    padding: 0;
    border: 0;
    border-right: 1px solid var(--color-border);
    border-radius: 0;
    background: none;
  }
  .pick:nth-of-type(7) {
    border-right: 0;
  }
  .pick.outside {
    background: var(--color-surface);
  }
  /* Thin and gray: enough to know which day it is. */
  .pick.selected {
    box-shadow: inset 0 0 0 1px var(--color-muted);
  }
  .phone .number {
    pointer-events: none;
  }
  .phone .entry {
    pointer-events: none;
  }
  /* Text in the month that fills the screen: the title, on up to two lines. */
  .phone .entry:not(.bar) {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    padding-block: 1px;
    line-height: 1.15;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .phone .entry:not(.bar) .time {
    display: none;
  }
  .bar {
    height: 7px;
    padding: 0;
    border-width: 0;
    border-radius: 4px;
    font-size: 0;
    line-height: 0;
  }
  .bar.timed {
    border-width: 2px;
  }
  .bar.before {
    border-left-width: 0;
  }
  .bar.after {
    border-right-width: 0;
  }
  .selected-day {
    display: flex;
    flex-direction: column;
    flex: none;
    height: calc(46% * var(--open, 0));
    overflow: hidden;
    border-top: 2px solid var(--color-border);
  }
  .selected-day.easing {
    transition: height 0.2s ease-out;
  }
  .head {
    padding: var(--space-2) var(--space-4) 0;
    touch-action: none;
  }
  .grip {
    display: block;
    width: 2.5rem;
    height: 4px;
    margin: 0 auto var(--space-1);
    border-radius: 2px;
    background: var(--color-border);
  }
  .head h2 {
    padding-bottom: var(--space-1);
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    /* Up and down is the list's own; sideways is for the days. */
    touch-action: pan-y;
    padding: 0 var(--space-4) var(--space-4);
  }
  .add-day {
    width: 100%;
    min-height: 2.75rem;
    margin-top: var(--space-3);
  }
</style>
