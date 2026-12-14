<!-- Adds a task or event, or changes one: a whole record, or one date of a
     series. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";

  import { api, toAppError } from "../api";
  import { emptyFields, fieldsOf, joinWhen, NO_COLOR, shiftDate, timeZone, type Fields } from "../itemForm";
  import { act, app, view, type Editing } from "../state.svelte";
  import ColorPicker from "./ColorPicker.svelte";

  let { editing, scope = "all" }: { editing?: Editing; scope?: "date" | "all" } = $props();

  // Fixed for the life of the form: another item gets a form of its own.
  const target = untrack(() => editing);
  const oneDate = untrack(() => scope) === "date";

  let kind = $state<"task" | "event">(target?.kind ?? "task");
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

  function startMoved() {
    if (fields.date) {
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
      start = joinWhen(fields.date, fields.time, kind === "task" ? "Due" : "Start");
      end = kind === "event" ? joinWhen(fields.endDate, fields.endTime, "End") : "";
      if (kind === "event" && !start) throw new Error("An event needs a date.");
      if (oneDate && !start) throw new Error("One date of a series needs a date.");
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

<form onsubmit={submit} novalidate aria-label={target ? "Edit" : "Add"}>
  {#if !target}
    <div class="row" role="group" aria-label="What to add">
      <button type="button" aria-pressed={kind === "task"} onclick={() => (kind = "task")}>Task</button>
      <button type="button" aria-pressed={kind === "event"} onclick={() => (kind = "event")}>Event</button>
    </div>
  {/if}

  <input bind:value={fields.title} placeholder="Title" aria-label="Title" disabled={!ready} />

  <div class="row">
    <span class="label">{kind === "task" ? "Due" : "From"}</span>
    <input type="date" bind:value={fields.date} onchange={startMoved} aria-label={kind === "task" ? "Due date" : "Start date"} />
    <input class="time" bind:value={fields.time} placeholder="HH:MM" aria-label={kind === "task" ? "Due time" : "Start time"} />
  </div>
  {#if kind === "event"}
    <div class="row">
      <span class="label">To</span>
      <input type="date" bind:value={fields.endDate} aria-label="End date" />
      <input class="time" bind:value={fields.endTime} placeholder="HH:MM" aria-label="End time" />
    </div>
  {/if}

  {#if !target}
    <label class="row">
      <span class="label">Repeat</span>
      <select bind:value={rrule}>
        <option value="">Once</option>
        <option value="FREQ=DAILY">Daily</option>
        <option value="FREQ=WEEKLY">Weekly</option>
        <option value="FREQ=MONTHLY">Monthly</option>
        <option value="FREQ=YEARLY">Yearly</option>
      </select>
    </label>
  {:else if rrule && !oneDate}
    <p class="muted">The repeat rule of a series cannot be changed.</p>
  {/if}

  <textarea bind:value={fields.description} rows="3" placeholder="Description" aria-label="Description" disabled={!ready}></textarea>

  {#if problem}<p role="alert">{problem}</p>{/if}

  <div class="row">
    <ColorPicker color={fields.color} preset={fields.preset} align="left" onpick={pick} />
    <span class="space"></span>
    {#if target}<button type="button" onclick={() => (view.editing = undefined)}>Cancel</button>{/if}
    <button disabled={!ready}>{target ? "Save" : kind === "task" ? "Add task" : "Add event"}</button>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .label {
    min-width: 3.5rem;
  }
  .time {
    width: 6em;
  }
  textarea {
    resize: vertical;
  }
  .space {
    flex: 1;
  }
  [aria-pressed="true"] {
    border-color: var(--color-accent);
    font-weight: 600;
  }
  [role="alert"] {
    color: var(--color-danger);
  }
</style>
