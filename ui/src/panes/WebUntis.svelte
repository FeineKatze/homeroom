<!-- The school timetable: Monday to Friday, or one of those days alone, periods
     down the side. The saved
     week is shown at once and replaced by what WebUntis says now. -->
<script lang="ts">
  import { SvelteMap } from "svelte/reactivity";
  import { untrack } from "svelte";

  import { api, toAppError, type Lesson, type Named, type TimeUnit, type WeekTable } from "../api";
  import Icon from "../components/Icon.svelte";
  import LessonDetails from "../components/LessonDetails.svelte";
  import { i18n } from "../i18n/index.svelte";
  import { layout } from "../layout.svelte";
  import { app, view } from "../state.svelte";
  import { dragX } from "../swipe";
  import { breaksBefore, currentMonday, dayProgress, placeDay, schoolDay, shiftDay, weekNumber } from "../untisWeek";

  /** A week is asked for again after this long. */
  const FRESH = 5 * 60_000;

  interface Loaded {
    table?: WeekTable;
    stale?: boolean;
    problem?: string;
    /** The school does not show this week, as opposed to something broken. */
    restricted?: boolean;
    loading?: boolean;
  }

  const t = $derived(i18n.t.untis);
  const open = $derived(view.left === "webuntis");
  /** Whose timetable the loaded weeks are. */
  const login = $derived(app.untis ? `${app.untis.server}/${app.untis.school}/${app.untis.user}` : "");

  const weeks = new SvelteMap<string, Loaded>();
  let monday = $state(currentMonday());
  /** The day shown alone, with room for more side by side; else the week. It is
      always one of `monday`'s week. */
  let alone = $state<string>();
  /** All of the class's lessons instead of one's own. */
  let wholeClass = $state(false);
  /** Known once a week with a class in it was seen. */
  let className = $state("");
  const keyOf = (day: string, whole: boolean) => `${day}/${whole}`;
  let selected = $state<{ lessons: Lesson[]; when: string }>();

  async function load(day: string, force = false) {
    const scope = wholeClass;
    const key = keyOf(day, scope);
    const known = weeks.get(key);
    if (known?.loading) return;
    const age = known?.table ? Date.now() - known.table.fetched_at : Infinity;
    if (!force && !known?.stale && !known?.problem && age < FRESH) return;
    const asked = login;
    weeks.set(key, { ...known, loading: true });
    try {
      let table = known?.table;
      if (!table) {
        table = (await api.commands.untisCachedWeek(day, scope)) ?? undefined;
        if (asked !== login) return;
        if (table) {
          weeks.set(key, { table, loading: true });
          className = table.class_name || className;
        }
      }
      const fetched = await api.commands.untisWeek(day, scope);
      if (asked !== login) return;
      weeks.set(key, { table: fetched.table, stale: fetched.stale });
      className = fetched.table.class_name || className;
    } catch (error) {
      if (asked !== login) return;
      const { code, message } = toAppError(error);
      const reason = (i18n.t.errors as Partial<Record<string, string>>)[code] ?? message;
      weeks.set(key, { table: weeks.get(key)?.table, problem: reason, restricted: code === "untis_not_allowed" });
    }
  }

  // Another login: what was loaded is someone else's.
  $effect(() => {
    void login;
    untrack(() => {
      weeks.clear();
      wholeClass = false;
      className = "";
      alone = undefined;
      selected = undefined;
    });
  });

  // The week on screen first, then the ones next to it.
  $effect(() => {
    if (!open || !login) {
      selected = undefined;
      return;
    }
    const day = monday;
    const key = keyOf(monday, wholeClass);
    untrack(() => {
      void load(day).then(() => {
        if (key !== keyOf(monday, wholeClass) || weeks.get(key)?.problem || weeks.get(key)?.stale) return;
        void load(shiftDay(day, 7));
        void load(shiftDay(day, -7));
      });
    });
  });

  /** WebUntis names a dropped teacher by the short name only: the full one comes
      from that teacher's other lessons, in any week that was loaded. */
  const fullNames = $derived(
    Object.fromEntries(
      [...weeks.values()]
        .flatMap((w) => w.table?.days ?? [])
        .flatMap((d) => d.lessons)
        .flatMap((l) => l.teachers)
        .filter((n) => n.id && n.long_name !== n.name)
        .map((n) => [n.name, n.long_name]),
    ),
  );
  const week = $derived(weeks.get(keyOf(monday, wholeClass)));
  const table = $derived(week?.table);
  const emptyDays = (first: string) => [0, 1, 2, 3, 4].map((i) => ({ date: shiftDay(first, i), lessons: [] }));
  /** Moves the line of the current time along, and today with it. */
  let now = $state(new Date());
  $effect(() => {
    if (!open) return;
    now = new Date();
    const timer = setInterval(() => (now = new Date()), 30_000);
    return () => clearInterval(timer);
  });
  const today = $derived(now.toLocaleDateString("sv"));
  const clock = $derived(now.toTimeString().slice(0, 5));

  /** What of a day is over: how much to gray from the top, and whether the line
      of the current time ends it. A day without lessons (a holiday) has no time
      running: nothing is drawn on it until it is over. */
  function past(day: string, lessons: Lesson[], grid: TimeUnit[]) {
    if (day > today) return;
    if (day < today) return { height: "100%", line: false };
    if (!lessons.length) return;
    const at = dayProgress(grid, clock);
    if (at === "before") return;
    if (at === "after") return { height: "100%", line: false };
    return { height: `calc(${at.rows} * var(--row) + ${at.breaks} * var(--break))`, line: true };
  }

  const date = (day: string, options: Intl.DateTimeFormatOptions) =>
    new Date(`${day}T00:00`).toLocaleDateString(i18n.id, options);
  const short = (day: string) => date(day, { day: "numeric", month: "short" });

  const mondayOf = (day: string) => currentMonday(new Date(`${day}T00:00`));
  /** Today, or on a weekend the coming Monday. */
  const home = $derived(mondayOf(today) > today ? mondayOf(today) : today);

  /** One step on: a school day when one is shown alone, else a week. */
  function go(by: number) {
    if (alone) {
      alone = schoolDay(alone, by);
      monday = mondayOf(alone);
    } else monday = shiftDay(monday, 7 * by);
    selected = undefined;
  }

  function goHome() {
    if (alone) alone = home;
    monday = currentMonday();
    selected = undefined;
  }

  function toggle(day: string) {
    alone = alone ? undefined : day;
    selected = undefined;
  }

  /** What is drawn `by` steps from what is shown. */
  function page(by: number) {
    if (!alone) return { first: shiftDay(monday, 7 * by), only: undefined };
    const only = by ? schoolDay(alone, by) : alone;
    return { first: mondayOf(only), only };
  }

  /** Where row `row` starts, with the breaks above it. */
  const top = (row: number) => `calc(${row} * var(--row) + ${breaks[row] ?? 0} * var(--break))`;
  const height = (row: number, rows: number) =>
    `calc(${rows} * var(--row) + ${(breaks[row + rows - 1] ?? 0) - (breaks[row] ?? 0)} * var(--break))`;
  /** Side by side: a phone has room for one only. */
  const max = $derived(layout.phone ? 1 : 2);
  /** A day alone takes as many as stay readable in its width. */
  let width = $state(0);
  const lanes = $derived(
    !alone ? max : Math.max(max, width ? Math.floor(width / (layout.phone ? 64 : 88)) : 8),
  );

  function measure(node: HTMLElement) {
    width = node.clientWidth;
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => (width = node.clientWidth));
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }
  const longDay = (day: string) => date(day, { weekday: "long", day: "numeric", month: "long" });

  /** A dropped teacher or room is sent as `---`: show who or what it was. */
  const dropped = (n: Named) => n.name === "---";
  const spoken = (n: Named, what: string) =>
    !n.instead_of ? n.name : dropped(n) ? t.dropped(what, n.instead_of) : t.replaced(n.name, n.instead_of);

  /** Columns and period times are drawn from any loaded week while the chosen
      one is still on its way, so that the grid does not blink. */
  const shape = $derived(table ?? [...weeks.values()].find((w) => w.table)?.table);
  const breaks = $derived(shape ? breaksBefore(shape.grid) : []);

  /** A phone's weeks follow the finger, as the calendar's months do: where they
      are dragged to, in pixels, and whether they are coming to rest. */
  let dx = $state(0);
  let settling = $state(false);
  let track = $state<HTMLElement>();

  function dragMove(by: number) {
    if (!settling) dx = by;
  }

  function dragEnd(by: number, speed: number) {
    if (settling) return;
    const width = track?.clientWidth || 1;
    // Far enough, or flicked: the next week (or the one before). Else back.
    const way = Math.abs(by) > width / 3 || Math.abs(speed) > 0.5 ? (by < 0 ? 1 : -1) : 0;
    settling = true;
    dx = -way * width;
    setTimeout(() => {
      // The new week takes the middle, and the strip goes back without moving.
      settling = false;
      if (way) go(way);
      dx = 0;
    }, 220);
  }

  /** Dragging over a card selects its text; that is not a click on it. */
  function show(lessons: Lesson[], day: string) {
    if (!layout.phone && window.getSelection()?.toString()) return;
    selected = { lessons, when: longDay(day) };
  }

  function choose(whole: boolean) {
    wholeClass = whole;
    selected = undefined;
  }

  const subject = (lesson: Lesson) => lesson.subjects.map((s) => s.name).join(", ") || lesson.activity || lesson.text;
  const label = (lesson: Lesson, day: string) =>
    [
      date(day, { weekday: "long" }),
      `${lesson.start}–${lesson.end}`,
      lesson.subjects.map((s) => s.long_name || s.name).join(", ") || lesson.activity,
      lesson.rooms.map((r) => spoken(r, t.room)).join(", "),
      ...lesson.teachers.filter((x) => x.instead_of).map((x) => spoken(x, t.teacher)),
      lesson.status === "regular" ? "" : t[lesson.status],
    ]
      .filter(Boolean)
      .join(", ");
</script>

{#snippet names(list: Named[])}
  {#each list as n, i (i)}
    {i ? ", " : ""}{#if !n.instead_of}{n.name}{:else if dropped(n)}<s class="changed">{n.instead_of}</s>{:else}<span
        class="changed">{n.name}</span
      >{/if}
  {/each}
{/snippet}

{#snippet days(first: string, only: string | undefined, grid: TimeUnit[])}
  {@const loaded = weeks.get(keyOf(first, wholeClass))}
  {@const shown = loaded?.table}
  {@const all = shown?.days ?? emptyDays(first)}
  {#each only ? [all.find((d) => d.date === only) ?? { date: only, lessons: [] }] : all as day (day.date)}
    {@const slots = placeDay(day.lessons, grid, lanes, !!only)}
    {@const over = past(day.date, day.lessons, grid)}
    <div class="day" class:today={day.date === today}>
      <button
        class="head"
        aria-label={only ? t.showWeek : t.showDay(longDay(day.date))}
        onclick={() => toggle(day.date)}
      >
        <span>{date(day.date, { weekday: "short" })}</span>
        <strong>{date(day.date, layout.phone ? { day: "numeric" } : { day: "numeric", month: "numeric" })}</strong>
      </button>
      <div class="lessons">
        {#each grid as unit, row (unit.start)}
          <div class="line" style:top={top(row)}></div>
        {/each}
        {#each slots.placed as p, i (i)}
          {@const strip = slots.folded.some((f) => f.row < p.row + p.rows && p.row < f.row + f.rows)}
          <button
            class="lesson {p.lesson.status}"
            style:top={top(p.row)}
            style:height={height(p.row, p.rows)}
            style:left="calc((100% - {strip ? 'var(--strip)' : '0px'}) * {p.lane / p.lanes})"
            style:width="calc((100% - {strip ? 'var(--strip)' : '0px'}) / {p.lanes})"
            style:--subject={p.lesson.colors && `#${p.lesson.colors.back}`}
            aria-label={label(p.lesson, day.date)}
            onclick={() => show([p.lesson], day.date)}
          >
            <strong>{@render names(p.lesson.teachers)}</strong>
            <span>{subject(p.lesson)}</span>
            <span>{@render names(p.lesson.rooms)}</span>
          </button>
        {/each}
        {#each slots.folded as f, i (i)}
          <button
            class="folded"
            class:cancelled={f.lessons.some((l) => l.status === "cancelled")}
            style:top={top(f.row)}
            style:height={height(f.row, f.rows)}
            aria-label={t.more(f.lessons.length, f.lessons.map((l) => label(l, day.date)).join("; "))}
            onclick={() => show(f.lessons, day.date)}
          >
            {f.lessons.length}
          </button>
        {/each}
        {#if over}
          <div class="past" class:now={over.line} style:height={over.height} aria-hidden="true"></div>
        {/if}
      </div>
    </div>
  {/each}
  <!-- Over the grid, not above it: nothing moves when a week cannot be had.
       With lessons to show, only a strip at the bottom. -->
  {#if loaded?.problem || loaded?.stale}
    <div class="cover" class:strip={!!shown}>
      <div class="message">
        {#if loaded.problem}
          {#if !shown}
            <Icon name="lock" size="2.5em" />
            <strong>{loaded.restricted ? t.restricted : t.failed}</strong>
          {/if}
          <p role="alert">{loaded.restricted ? t.restrictedText : loaded.problem}</p>
        {:else if shown}
          <p role="status">{t.stale(new Date(shown.fetched_at).toLocaleString(i18n.id, { dateStyle: "medium", timeStyle: "short" }))}</p>
        {/if}
        <button onclick={() => load(first, true)}>{i18n.t.app.tryAgain}</button>
      </div>
    </div>
  {/if}
{/snippet}

{#if !app.untis}
  <div class="not-set-up">
    <p>{t.setUp}</p>
    <p class="muted">{t.setUpHint}</p>
    <button onclick={() => (view.left = "settings")}>{t.openSettings}</button>
  </div>
{:else}
  <div class="untis" class:phone={layout.phone}>
    <header>
      <span class="who muted">{app.untis.user}</span>
      <button aria-label={alone ? t.previousDay : t.previousWeek} onclick={() => go(-1)}>&lt;</button>
      <h2 aria-live="polite">
        {alone
          ? date(alone, { weekday: "short", day: "numeric", month: "short" })
          : `${short(monday)} – ${short(shiftDay(monday, 4))}`}
      </h2>
      <button aria-label={alone ? t.nextDay : t.nextWeek} onclick={() => go(1)}>&gt;</button>
      <button disabled={alone ? alone === home : monday === currentMonday()} onclick={goHome}>
        {i18n.t.calendar.today}
      </button>
    </header>

    {#if className}
      <div class="scope" role="group" aria-label={t.timetable}>
        <button aria-pressed={!wholeClass} onclick={() => choose(false)}>{t.mine}</button>
        <button aria-pressed={wholeClass} onclick={() => choose(true)}>{className}</button>
      </div>
    {/if}

    <!-- Without any week there is no grid to put this into. -->
    {#if !shape && week?.problem}
      <p class="note problem" role="alert">{week.problem}</p>
      <button class="retry" onclick={() => load(monday, true)}>{i18n.t.app.tryAgain}</button>
    {/if}

    {#if shape}
      <div
        class="week"
        style:--height="calc({shape.grid.length} * var(--row) + {breaks.at(-1) ?? 0} * var(--break))"
        use:dragX={layout.phone ? { move: dragMove, end: dragEnd } : undefined}
      >
        <div class="times">
          <div class="head">
            <span>{t.weekShort(weekNumber(monday))}</span>
            <strong>{date(monday, { month: "short" })}</strong>
          </div>
          <div class="lessons">
            {#each shape.grid as unit, row (unit.start)}
              <div class="period" style:top={top(row)}>
                <span>{unit.start}</span>
                <strong>{unit.name}.</strong>
                <span>{unit.end}</span>
              </div>
            {/each}
          </div>
        </div>
        <div class="viewport" use:measure>
          {#if layout.phone}
            <!-- The weeks before and after are drawn too, to be dragged in. -->
            <div class="track" class:settling style:--dx="{dx}px" bind:this={track}>
              {#each [-1, 0, 1] as by (by)}
                {@const { first, only } = page(by)}
                <div class="days" class:alone inert={by !== 0} aria-hidden={by !== 0 || undefined}>
                  {@render days(first, only, shape.grid)}
                </div>
              {/each}
            </div>
          {:else}
            <div class="days" class:alone>{@render days(monday, alone, shape.grid)}</div>
          {/if}
        </div>
      </div>
    {:else if week?.loading}
      <p class="note muted" role="status">{i18n.t.app.loading}</p>
    {/if}
  </div>
  {#if selected}
    <LessonDetails {fullNames} lessons={selected.lessons} when={selected.when} onclose={() => (selected = undefined)} />
  {/if}
{/if}

<style>
  .not-set-up {
    padding: var(--space-4);
  }
  .untis {
    --row: 4rem;
    --break: 0.75rem;
    --time: 3.25rem;
    --strip: 1.25rem;
    padding: var(--space-2);
  }
  .untis.phone {
    --time: 2.5rem;
    padding: var(--space-2) var(--space-1);
    font-size: 0.8rem;
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }
  .who {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  h2 {
    margin: 0;
    font-size: 1rem;
    white-space: nowrap;
    text-align: center;
  }
  .scope {
    display: flex;
    gap: var(--space-1);
    margin-bottom: var(--space-2);
  }
  .scope button {
    flex: 1;
    max-width: 10rem;
  }
  /* The grid's text is small on a phone; these are ordinary controls. */
  .phone .scope button {
    font-size: 1rem;
  }
  .scope [aria-pressed="true"] {
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
  .changed {
    padding-inline: 2px;
    border-radius: 3px;
    background: var(--color-success);
    color: var(--color-on-accent);
  }
  /* Below the days' names. */
  .cover {
    position: absolute;
    inset: calc(2.75rem + var(--space-2)) 0 0;
    display: flex;
    justify-content: center;
    align-items: center;
    border-radius: var(--radius-2);
    background: var(--color-surface);
    text-align: center;
  }
  .message {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-4);
    font-size: 1rem;
  }
  .message p {
    margin: 0;
  }
  .message strong {
    font-size: 1.3em;
  }
  .cover.strip {
    inset: auto 0 0;
    border: 1px solid var(--color-accent);
  }
  .note {
    margin: 0 0 var(--space-2);
  }
  .retry {
    margin-bottom: var(--space-2);
  }
  .week {
    display: flex;
    gap: 2px;
  }
  /* Up and down scrolls; sideways drags the weeks. */
  .phone .week {
    touch-action: pan-y;
  }
  .times {
    flex: 0 0 var(--time);
  }
  .viewport {
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }
  .track {
    display: flex;
    transform: translateX(calc(-100% + var(--dx)));
  }
  .track.settling {
    transition: transform 0.2s ease-out;
  }
  .days {
    position: relative;
    flex: 0 0 100%;
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    column-gap: 2px;
    min-width: 0;
  }
  .days.alone {
    grid-template-columns: minmax(0, 1fr);
  }
  /* The times' head, and the days', which are buttons. */
  .head {
    box-sizing: border-box;
    width: 100%;
    padding: 0;
    border: 1px solid transparent;
    background: transparent;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 2.75rem;
    margin-bottom: var(--space-2);
    border-radius: var(--radius-1);
    line-height: 1.2;
    color: var(--color-muted);
  }
  .head strong {
    color: var(--color-text);
  }
  .today .head {
    background: var(--color-hover);
    color: var(--color-text);
  }
  .day {
    min-width: 0;
  }
  .lessons {
    position: relative;
    height: var(--height);
    /* Keeps what lies over the lessons below the messages over the grid. */
    isolation: isolate;
  }
  /* What is over fades toward the page; clicks go through to the lesson. */
  .past {
    position: absolute;
    inset: 0 0 auto;
    z-index: 1;
    background: color-mix(in srgb, var(--color-bg) 55%, transparent);
    pointer-events: none;
  }
  .past.now {
    border-bottom: 2px solid var(--color-accent);
  }
  .line {
    position: absolute;
    inset-inline: 0;
    border-top: 1px solid var(--color-border);
  }
  .period {
    position: absolute;
    inset-inline: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    align-items: center;
    height: var(--row);
    box-sizing: border-box;
    border-top: 1px solid var(--color-border);
    font-size: 0.75em;
    color: var(--color-muted);
  }
  .period strong {
    font-size: 1.3em;
  }
  /* Several of these must fit a day's width: smaller than other controls. */
  .lesson,
  .folded {
    position: absolute;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    /* A little air between neighbors. */
    border: 2px solid transparent;
    border-radius: var(--radius-1);
    background: var(--color-surface);
    background-clip: padding-box;
    font-size: inherit;
    line-height: 1.25;
  }
  /* On a PC the mouse selects what is on a card. */
  .untis:not(.phone) .lesson {
    user-select: text;
    cursor: pointer;
  }
  .lesson {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 2px 2px 2px 9px;
    text-align: start;
  }
  /* The subject's color, as a bar at the side. */
  .lesson::before {
    content: "";
    position: absolute;
    inset: 3px auto 3px 2px;
    width: 4px;
    border-radius: var(--radius-round);
    background: var(--subject, var(--color-no-color));
  }
  .lesson > * {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lesson.irregular {
    border-color: var(--color-success);
    background: color-mix(in srgb, var(--color-success) 15%, var(--color-surface));
  }
  .lesson.cancelled {
    border-color: var(--color-danger);
    background: color-mix(in srgb, var(--color-danger) 15%, var(--color-surface));
  }
  .lesson.cancelled > * {
    text-decoration: line-through;
    color: var(--color-muted);
  }
  .folded {
    right: 0;
    width: var(--strip);
    display: grid;
    place-content: center;
    padding: 0;
    font-weight: bold;
  }
  .folded.cancelled {
    background-color: color-mix(in srgb, var(--color-danger) 70%, var(--color-surface));
  }
  /* The marked ones have colors of their own, which would hide the usual hint. */
  @media (hover: hover) {
    .lesson.irregular:hover {
      border-color: var(--color-accent);
      background: color-mix(in srgb, var(--color-success) 30%, var(--color-hover));
    }
    .lesson.cancelled:hover {
      border-color: var(--color-accent);
      background: color-mix(in srgb, var(--color-danger) 30%, var(--color-hover));
    }
    .folded.cancelled:hover {
      border-color: var(--color-accent);
      background-color: color-mix(in srgb, var(--color-danger) 85%, var(--color-hover));
    }
  }
</style>
