<!-- Adds a task or event, or changes one: a whole record, or one date of a
     series. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { onMount, untrack } from "svelte";

  import { api, toAppError } from "../api";
  import { readDate } from "../format";
  import { emptyFields, fieldsOf, joinWhen, NO_COLOR, shiftDate, timeZone, type Fields } from "../itemForm";
  import { act, app, view, type Editing } from "../state.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import DateField from "./DateField.svelte";

  let {
    editing,
    scope = "all",
    adds = "task",
  }: { editing?: Editing; scope?: "date" | "all"; adds?: "task" | "event" } = $props();

  // Fixed for the life of the form: another item gets a form of its own.
  const target = untrack(() => editing);
  const oneDate = untrack(() => scope) === "date";

  const kind = target?.kind ?? untrack(() => adds);
  let rrule = $state("");
  let fields = $state<Fields>(emptyFields());
  /** What the form was filled with: only what differs from it is sent. */
  let initial = emptyFields();
  let ready = $state(!target);
  let problem = $state("");
  /** The start date before the last change of it, for moving the end along. */
  let startDate = "";

  function fill(next: Fields) {
    initial = next;
    fields = { ...next };
    startDate = next.date;
    ready = true;
  }

  onMount(async () => {
    if (!target) return;
    try {
      // A row shows one date; all dates are changed from the series itself.
      const item = oneDate || !target.item.date ? target.item : await api.commands.getItem(target.item.id);
      rrule = item.rrule ?? "";
      fill(fieldsOf(item));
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

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    problem = "";
    let start: string, end: string, before: [string, string];
    try {
      start = joinWhen(fields.date, fields.time, kind === "task" ? i18n.t.form.due : i18n.t.form.start);
      end = kind === "event" ? joinWhen(fields.endDate, fields.endTime, i18n.t.form.end) : "";
      if (kind === "event" && !start) throw new Error(i18n.t.form.eventNeedsDate);
      if (oneDate && !start) throw new Error(i18n.t.form.oneDateNeedsDate);
      before = [joinWhen(initial.date, initial.time, ""), joinWhen(initial.endDate, initial.endTime, "")];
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

    await act(async (c) => {
      if (!target) {
        const rest = [color, description || null, preset] as const;
        if (kind === "task") await c.addTask(title, start || null, rrule || null, timeZone(), ...rest);
        else await c.addEvent(title, start, end || null, rrule || null, timeZone(), ...rest);
      } else {
        const { id, date } = target.item;
        const name = changed(title, initial.title);
        const text = changed(description, initial.description);
        if (oneDate) await c.editOccurrence(id, date!, name, from, to, tz, color, preset, text);
        else if (kind === "task") await c.updateTask(id, name, from, tz, color, text, preset);
        else await c.updateEvent(id, name, from, to, tz, color, text, preset);
      }
      done = true;
    });

    if (!done) return;
    if (target) view.editing = undefined;
    else {
      rrule = "";
      fill(emptyFields());
    }
  }
</script>

{#snippet when(label: string, names: [string, string], end: boolean)}
  <div class="when">
    <span>{label}</span>
    {#if end}
      <DateField bind:value={fields.endDate} label={names[0]} />
      <input class="time" bind:value={fields.endTime} placeholder={i18n.t.form.time} aria-label={names[1]} />
    {:else}
      <DateField bind:value={fields.date} label={names[0]} onchange={startMoved} />
      <input class="time" bind:value={fields.time} placeholder={i18n.t.form.time} aria-label={names[1]} />
    {/if}
  </div>
{/snippet}

<!-- Arranged as in Layout.png. -->
<form onsubmit={submit} novalidate aria-label={target
    ? kind === "task" ? i18n.t.form.editTask : i18n.t.form.editEvent
    : kind === "task" ? i18n.t.form.addTask : i18n.t.form.addEvent}>
  <div class="row">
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

  <textarea bind:this={description} bind:value={fields.description} rows="2" placeholder={i18n.t.form.description} aria-label={i18n.t.form.description} disabled={!ready}></textarea>

  {#if target && rrule && !oneDate}
    <p class="muted">{i18n.t.form.ruleLocked}</p>
  {/if}
  {#if problem}<p role="alert">{problem}</p>{/if}

  <div class="row">
    <div class="color"><ColorPicker color={fields.color} preset={fields.preset} align="left" onpick={pick} /></div>
    {#if !target}
      <select bind:value={rrule} aria-label={i18n.t.repeat.label}>
        <option value="">{i18n.t.repeat.once}</option>
        <option value="FREQ=DAILY">{i18n.t.repeat.daily}</option>
        <option value="FREQ=WEEKLY">{i18n.t.repeat.weekly}</option>
        <option value="FREQ=MONTHLY">{i18n.t.repeat.monthly}</option>
        <option value="FREQ=YEARLY">{i18n.t.repeat.yearly}</option>
      </select>
    {/if}
    {#if target}<button type="button" onclick={() => (view.editing = undefined)}>{i18n.t.common.cancel}</button>{/if}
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
  .time {
    width: 5.5em;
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
  .submit {
    min-width: 5rem;
  }
  [role="alert"] {
    color: var(--color-danger);
  }
</style>
