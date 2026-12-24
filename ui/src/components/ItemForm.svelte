<!-- Adds a task or event, or changes one: a whole record, or one date of a
     series. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { onMount, untrack } from "svelte";

  import { api, toAppError } from "../api";
  import { readDate, showDate } from "../format";
  import { layout } from "../layout.svelte";
  import {
    emptyFields,
    fieldsOf,
    fromReminder,
    joinWhen,
    NO_COLOR,
    ruleChoice,
    shiftDate,
    timeZone,
    type Fields,
    type Reminder,
  } from "../itemForm";
  import { app, attempt, closeEdit, view, type Editing, showTab } from "../state.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import DateField from "./DateField.svelte";
  import ReminderFields from "./ReminderFields.svelte";
  import TimeField from "./TimeField.svelte";

  let {
    editing,
    scope = "all",
    adds = "task",
  }: { editing?: Editing; scope?: "date" | "all"; adds?: "task" | "event" } = $props();

  // Fixed for the life of the form: another item gets a form of its own.
  const target = untrack(() => editing);
  const oneDate = untrack(() => scope) === "date";

  const kind = target?.kind ?? untrack(() => adds);
  let fields = $state<Fields>(emptyFields());
  /** What the form was filled with: only what differs from it is sent. */
  let initial = $state(emptyFields());
  let ready = $state(!target);
  let problem = $state("");
  /** Being saved: a second press must not add it twice. */
  let saving = false;
  /** The start date before the last change of it, for moving the end along. */
  let startDate = "";

  /** The box for notifying at the start was clicked: it keeps what was chosen. */
  let startChosen = $state(false);

  // Until then a new item follows the setting, which may arrive or change later.
  $effect(() => {
    if (!target && !startChosen) fields.remind.atStart = app.notifyOnStart;
  });

  function fill(next: Fields) {
    startChosen = false;
    initial = next;
    fields = { ...next, remind: { ...next.remind } };
    startDate = next.date;
    ready = true;
  }

  /** The day filled in from the calendar. */
  let filled = "";

  // A day picked in the calendar fills the dates of the add forms, until
  // Manage is left again.
  $effect(() => {
    const day = view.adding?.date;
    if (target) return;
    untrack(() => {
      if (day) {
        fields.date = day;
        fields.endDate = kind === "event" ? day : "";
        startDate = day;
      } else if (filled && !fields.title && fields.date === filled) {
        // Nothing was typed into this one, so its date goes again.
        fields.date = fields.endDate = startDate = "";
      }
      filled = day ?? "";
    });
  });

  onMount(async () => {
    if (!target) return;
    try {
      // A row shows one date; all dates are changed from the series itself.
      const item = oneDate || !target.item.date ? target.item : await api.commands.getItem(target.item.id);
      const fields = fieldsOf({ ...item, remind: item.remind });
      fill({ ...fields, rrule: ruleChoice(fields.rrule) });
    } catch (e) {
      problem = toAppError(e).message;
    }
  });

  let description = $state<HTMLTextAreaElement>();

  // As tall as what is in it, also after the form is filled or emptied.
  $effect(() => {
    void fields.description;
    const box = description;
    if (!box) return;
    box.style.height = "auto";
    // Nothing to measure while out of sight; the normal size stays then.
    if (box.scrollHeight) box.style.height = `${box.scrollHeight + box.offsetHeight - box.clientHeight}px`;
  });

  const allDay = $derived(!fields.time.trim());
  /** Nothing without a date can be reminded of. */
  const dated = $derived(!!fields.date.trim());
  /** Only something with a time has a start to notify at. */
  const showStart = $derived(dated && !allDay && !oneDate);
  const customReminder = $derived(!oneDate && dated && fields.remind.choice === "custom");
  const known = ["", "FREQ=DAILY", "FREQ=WEEKLY", "FREQ=MONTHLY", "FREQ=YEARLY"];

  function startMoved() {
    // Half typed dates have nothing to move by.
    if (readDate(fields.date)) {
      fields.endDate = shiftDate(fields.endDate, startDate, fields.date);
      startDate = fields.date;
    }
  }

  function pick(color: string | null, preset: string | null) {
    fields.preset = preset || null;
    const followed = app.presets.find((p) => p.id === preset);
    fields.color = followed?.color ?? (color || NO_COLOR);
  }

  /** The color arguments: `null` for unchanged, `""` for none. */
  function paint(): [color: string | null, preset: string | null] {
    if (fields.preset === initial.preset && fields.color === initial.color) return [null, null];
    if (fields.preset) return [null, fields.preset];
    return [fields.color === NO_COLOR ? "" : fields.color, null];
  }

  const changed = (now: string, before: string) => (now === before ? null : now);

  const series = !!target?.item.date && !oneDate;

  async function remove() {
    const { id, date } = target!.item;
    const failed = await attempt(
      (c) => (oneDate ? c.skipOccurrence(id, date!) : kind === "task" ? c.deleteTask(id) : c.deleteEvent(id)),
      "items",
    );
    problem = failed ?? "";
    if (!failed) closeEdit();
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;
    problem = "";
    let start: string, end: string, before: [string, string];
    let reminder: string | null = null;
    try {
      if (!fields.title.trim()) throw new Error(i18n.t.form.needsTitle);
      start = joinWhen(fields.date, fields.time, kind === "task" ? i18n.t.form.due : i18n.t.form.start);
      end = kind === "event" ? joinWhen(fields.endDate, fields.endTime, i18n.t.form.end) : "";
      if (kind === "event" && !start) throw new Error(i18n.t.form.eventNeedsDate);
      if (end && start.includes("T") !== end.includes("T")) throw new Error(i18n.t.form.mixedTimes);
      if (oneDate && !start) throw new Error(i18n.t.form.oneDateNeedsDate);
      before = [joinWhen(initial.date, initial.time, ""), joinWhen(initial.endDate, initial.endTime, "")];
      if (!oneDate && start) {
        const timed = start.includes("T");
        const chosen = fromReminder(fields.remind, !timed);
        if (chosen === null) throw new Error(i18n.t.form.badReminder);
        const stored = target ? fromReminder(initial.remind, !initial.time) : "";
        if (chosen !== stored) reminder = chosen;
      }
    } catch (e) {
      problem = (e as Error).message;
      return;
    }
    const { title, description } = fields;
    const [color, preset] = paint();
    // Start and end go together, so that the end stays as shown.
    const moved = start !== before[0] || end !== before[1];
    const [from, to] = moved ? [start, kind === "event" ? end : null] : [null, null];
    const tz = moved ? timeZone() : null;
    let done = false;
    /** Added, though not all of it could be saved. */
    let partly = false;
    saving = true;
    const rrule = fields.rrule;

    const failed = await attempt(async (c) => {
      if (!target) {
        const rest = [color, description || null, preset] as const;
        const id =
          kind === "task"
            ? await c.addTask(title, start || null, rrule || null, timeZone(), ...rest)
            : await c.addEvent(title, start, end || null, rrule || null, timeZone(), ...rest);
        // It is there now: a failure from here on must not add it again.
        done = partly = true;
        if (reminder !== null) await c.setReminder(id, reminder);
        partly = false;
      } else {
        const { id, date } = target.item;
        const name = changed(title, initial.title);
        const text = changed(description, initial.description);
        if (oneDate) await c.editOccurrence(id, date!, name, from, to, tz, color, preset, text);
        else if (kind === "task") await c.updateTask(id, name, from, tz, color, text, preset);
        else await c.updateEvent(id, name, from, to, tz, color, text, preset);
        // Before the rule, so that a new series takes it along.
        if (reminder !== null) await c.setReminder(id, reminder);
        if (rrule !== initial.rrule) await c.setRepeat(id, date, rrule);
      }
      done = true;
    }, "items");

    saving = false;
    problem = failed ?? "";
    if (partly && failed) problem = i18n.t.form.addedWithoutReminder(failed);
    if (!done) return;
    if (target) closeEdit();
    else {
      fill(emptyFields());
      // What went wrong is said here, so stay.
      if (partly) return;
      // Added from the calendar: back there.
      if (view.adding) showTab("calendar");
      // On a phone the form has a screen of its own, which is left once done.
      else if (layout.phone) closeEdit();
    }
  }
</script>

{#snippet when(label: string, names: [string, string], end: boolean)}
  <div class="when">
    <span>{label}</span>
    {#if end}
      <DateField bind:value={fields.endDate} label={names[0]} />
      <TimeField bind:value={fields.endTime} label={names[1]} />
    {:else}
      <DateField bind:value={fields.date} label={names[0]} onchange={startMoved} />
      <TimeField bind:value={fields.time} label={names[1]} />
    {/if}
  </div>
{/snippet}

<!-- Arranged as in Layout.png. -->
<form class:phone={layout.phone} onsubmit={submit} novalidate aria-label={target
    ? kind === "task" ? i18n.t.form.editTask : i18n.t.form.editEvent
    : kind === "task" ? i18n.t.form.addTask : i18n.t.form.addEvent}>
  <div class="row first">
    <input
      class="title"
      bind:value={fields.title}
      placeholder={kind === "task" ? i18n.t.form.newTask : i18n.t.form.newEvent}
      aria-label={i18n.t.form.title}
      disabled={!ready}
    />
    {#if kind === "task"}{@render when(i18n.t.form.due, [i18n.t.form.dueDate, i18n.t.form.dueTime], false)}{/if}
  </div>
  {#if kind === "event"}
    <div class="row">
      {@render when(i18n.t.form.from, [i18n.t.form.startDate, i18n.t.form.startTime], false)}
      {@render when(i18n.t.form.to, [i18n.t.form.endDate, i18n.t.form.endTime], true)}
    </div>
  {/if}

  {#if problem}<p role="alert">{problem}</p>{/if}

  <textarea bind:this={description} bind:value={fields.description} rows="2" placeholder={i18n.t.form.description} aria-label={i18n.t.form.description} disabled={!ready}></textarea>

  {#if target?.item.date && fields.rrule !== initial.rrule}
    <p class="muted">{i18n.t.form.ruleFrom(showDate(target.item.date))}</p>
  {/if}

  {#snippet atStart()}
    <label class="start">
      <input type="checkbox" bind:checked={fields.remind.atStart} onchange={() => (startChosen = true)} disabled={!ready} />
      {i18n.t.remind.atStart}
    </label>
  {/snippet}

  {#if !layout.phone && (showStart || customReminder)}
    <!-- Ends where the reminder menu below it ends. -->
    <div class="custom" class:editing={target}>
      {#if showStart}{@render atStart()}{/if}
      <!-- Kept (unseen) beside the checkbox, so that the line does not change height
           when the custom reminder is chosen. -->
      <div class="fields" class:unseen={!customReminder} inert={!customReminder}>
        <ReminderFields bind:reminder={fields.remind} {allDay} />
      </div>
    </div>
  {/if}
  {#if layout.phone && showStart}{@render atStart()}{/if}

  <div class="row">
    <div class="color"><ColorPicker color={fields.color} preset={fields.preset} align="left" onpick={pick} /></div>
    <!-- On a phone between the color and the menus, which are side by side below. -->
    {#if layout.phone && customReminder}
      <div class="custom"><ReminderFields bind:reminder={fields.remind} {allDay} /></div>
    {/if}
    <select bind:value={fields.rrule} aria-label={i18n.t.repeat.label} disabled={!ready}>
      <option value="">{i18n.t.repeat.once}</option>
      <option value="FREQ=DAILY">{i18n.t.repeat.daily}</option>
      <option value="FREQ=WEEKLY">{i18n.t.repeat.weekly}</option>
      <option value="FREQ=MONTHLY">{i18n.t.repeat.monthly}</option>
      <option value="FREQ=YEARLY">{i18n.t.repeat.yearly}</option>
      {#if !known.includes(fields.rrule)}<option value={fields.rrule}>{fields.rrule}</option>{/if}
    </select>
    {#if !oneDate}
      <select
        value={fields.remind.choice}
        onchange={(e) => (fields.remind.choice = e.currentTarget.value as Reminder["choice"])}
        aria-label={i18n.t.remind.label}
        title={dated ? undefined : i18n.t.remind.needsDate}
        disabled={!ready || !dated}
      >
        <option value="">{allDay ? i18n.t.remind.standardDay : i18n.t.remind.standard}</option>
        <option value="off">{i18n.t.remind.off}</option>
        <option value="day">{i18n.t.remind.dayBefore}</option>
        <option value="custom">{i18n.t.remind.customChoice}</option>
      </select>
    {/if}
    <div class="break" aria-hidden="true"></div>
    {#if target}
      <button
        type="button"
        class="delete"
        title={oneDate ? i18n.t.item.skipHint : series ? i18n.t.item.deleteSeries : i18n.t.item.deleteHint}
        onclick={remove}>{i18n.t.item.delete}</button
      >
      <button type="button" onclick={() => closeEdit()}>{i18n.t.common.cancel}</button>
    {/if}
    <button class="submit" disabled={!ready}>{target ? i18n.t.common.save : i18n.t.common.add}</button>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .row,
  .when {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .row {
    flex-wrap: wrap;
  }
  .title {
    flex: 1;
    min-width: 10rem;
  }
  .row > .title:only-child {
    width: 100%;
  }
  .when {
    flex: 1;
  }
  .row > .title + .when {
    flex: none;
  }
  textarea {
    flex: none;
    resize: none;
    /* Beyond this it scrolls. */
    max-height: 12rem;
  }
  .color {
    flex: 1;
  }
  .color :global(.picker > button) {
    width: 100%;
  }
  /* A known width, which the custom reminder above leaves free. */
  .row > button {
    width: 5rem;
  }
  .start {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .fields {
    flex: 1;
  }
  .unseen {
    visibility: hidden;
  }
  .start input {
    flex: none;
    margin: 0;
    width: 19px;
    height: 19px;
  }
  .custom {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding-right: calc(5rem + var(--space-2));
  }
  .custom.editing {
    padding-right: calc(15rem + 3 * var(--space-2));
  }
  .delete:hover:not(:disabled) {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
  [role="alert"] {
    color: var(--color-danger);
  }
  .break {
    display: none;
  }

  /* Fingers: one column, and every control at least 44px. */
  /* The same small space between all lines. The larger one above the buttons
     comes from .break, which is a line of its own and so has a gap on both sides. */
  .phone {
    gap: var(--space-2);
  }
  .phone :global(input:not([type="checkbox"])),
  .phone :global(select),
  .phone :global(textarea) {
    min-height: 2.75rem;
  }
  .phone :global(button) {
    min-height: 2.75rem;
  }
  .phone .row {
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-2);
  }
  .phone .title {
    min-width: 0;
  }
  .phone .row > .title + .when {
    flex: 1;
  }
  .phone .when {
    display: grid;
    grid-template-columns: 3.5rem minmax(0, 1fr) auto;
  }
  .phone .row:last-child {
    flex-direction: row;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .phone .color {
    flex: 1 1 100%;
  }
  .phone .row:last-child > select {
    flex: 1 1 calc(50% - var(--space-2));
    min-width: 0;
    /* Room for the text: less space around it, and "…" if it still does not fit. */
    padding-left: var(--space-2);
    padding-right: 1.6em;
    text-overflow: ellipsis;
  }
  .phone .break {
    display: block;
    flex-basis: 100%;
    height: 0;
  }
  .phone .row > button {
    flex: 1;
    width: auto;
  }
  .phone .start {
    min-height: 2.75rem;
  }
  .phone .custom {
    flex: 1 1 100%;
    padding-right: 0;
  }
  .phone .submit {
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
</style>
