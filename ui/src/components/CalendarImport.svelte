<!-- Adding a calendar (`.ics`): paste a link or the text, look at what it holds,
     then import. The whole screen on a phone, a window on a PC. -->
<script lang="ts">
  import { onMount } from "svelte";

  import { api, toAppError, type CalendarPreview, type Imported, type ImportGroup, type PreviewEntry } from "../api";
  import { formatWhen } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { layout } from "../layout.svelte";
  import { onBack } from "../platform/back";
  import { app, attempt } from "../state.svelte";
  import ColorPicker from "./ColorPicker.svelte";

  /** More rows than anyone reads through. */
  const SHOWN = 200;
  /** What an entry without a color of its own looks like. */
  const NO_COLOR = "#808080";

  let { onclose }: { onclose: () => void } = $props();

  const t = $derived(i18n.t.calendarImport);

  let source = $state("");
  let preview = $state<CalendarPreview>();
  let done = $state<Imported>();
  let busy = $state(false);
  let problem = $state("");
  let color = $state(NO_COLOR);
  let preset = $state<string | null>(null);
  let includePast = $state(false);
  let standardReminders = $state(false);
  let group = $state(true);
  /** The calendars imported before, and the one about to be deleted. */
  let groups = $state<ImportGroup[]>([]);
  let deleting = $state("");
  let undone = $state(false);

  const added = (e: PreviewEntry) => !e.known && (includePast || !e.past);
  const count = $derived(preview?.entries.filter(added).length ?? 0);
  const known = $derived(preview?.entries.filter((e) => e.known).length ?? 0);
  const past = $derived(preview?.entries.filter((e) => e.past && !e.known).length ?? 0);

  /** With nothing new, there may still be colors to bring into line. */
  const recolor = $derived(!count && group ? (preview?.ungrouped ?? 0) : 0);
  const shownColor = $derived(preset || color !== NO_COLOR ? color : ((group && preview?.group_color) || NO_COLOR));

  async function list() {
    try {
      groups = await api.commands.listImports();
    } catch (e) {
      problem = toAppError(e).message;
    }
  }

  // These reload everything: a group makes or removes a color preset too.
  async function remove(id: string) {
    busy = true;
    problem = (await attempt((c) => c.deleteImport(id))) ?? "";
    deleting = "";
    await list();
    busy = false;
  }

  async function refresh(id: string) {
    busy = true;
    undone = false;
    let result: Imported | undefined;
    problem = (await attempt(async (c) => (result = await c.refreshImport(id)))) ?? "";
    done = result;
    busy = false;
  }

  async function undo() {
    busy = true;
    const ids = done!.ids;
    problem = (await attempt((c) => c.undoImport(ids))) ?? "";
    undone = !problem;
    busy = false;
  }

  async function read(event: SubmitEvent) {
    event.preventDefault();
    problem = "";
    busy = true;
    try {
      preview = await api.commands.previewCalendar(source);
    } catch (e) {
      const { code, message } = toAppError(e);
      problem = (i18n.t.errors as Partial<Record<string, string>>)[code] ?? message;
    }
    busy = false;
  }

  async function add() {
    problem = "";
    busy = true;
    const text = preview!.text;
    const options = {
      color: preset || color === NO_COLOR ? null : color,
      preset,
      include_past: includePast,
      standard_reminders: standardReminders,
      group,
      // Kept if it is a link, to refresh the calendar later.
      link: source,
    };
    let result: Imported | undefined;
    problem = (await attempt(async (c) => (result = await c.importCalendar(text, options)))) ?? "";
    done = result;
    busy = false;
  }

  function pick(picked: string | null, id: string | null) {
    preset = id || null;
    color = app.presets.find((p) => p.id === id)?.color ?? (picked || NO_COLOR);
  }

  const tags = (e: PreviewEntry) =>
    [e.known ? t.known : "", e.past ? t.past : "", e.repeats ? t.repeats : "", e.alarm ? t.alarm : ""].filter(Boolean);

  function escape(event: KeyboardEvent) {
    // Escape in the color choices closes those only.
    if (event.key === "Escape" && !(event.target as Element).closest?.(".picker")) onclose();
  }

  let box = $state<HTMLTextAreaElement>();
  onMount(() => {
    box?.focus();
    void list();
    return onBack(onclose);
  });
</script>

<svelte:window onkeydown={escape} />

<div class="backdrop" role="presentation"></div>
<div class="sheet" class:phone={layout.phone} role="dialog" aria-label={t.title}>
  <h2>{t.title}</h2>

  <!-- Only this scrolls: the title and the buttons stay put. -->
  <div class="body">
    {#if done}
      <p role="status">{undone ? t.undone : t.done(done.added, done.recolored)}</p>
    {:else if preview}
      <p role="status">
        {t.counts(count, past, known, preview.skipped.length)}
      </p>
      <ul>
        {#each preview.entries.slice(0, SHOWN) as e, i (i)}
          <li class:left={!added(e)}>
            <strong>{e.title}</strong>
            <span class="muted">
              {[e.start ? formatWhen(e.start) + (e.end ? ` – ${formatWhen(e.end)}` : "") : "", ...tags(e)]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </li>
        {/each}
      </ul>
      {#if preview.entries.length > SHOWN}
        <p class="muted">{t.more(preview.entries.length - SHOWN)}</p>
      {/if}
      {#if preview.skipped.length}
        <h3>{t.skipped}</h3>
        <ul>
          {#each preview.skipped.slice(0, SHOWN) as s, i (i)}
            <li>
              <strong>{s.title || t.untitled}</strong>
              <span class="muted">{t.reasons[s.reason.code]}{"value" in s.reason ? `: ${s.reason.value}` : ""}</span>
            </li>
          {/each}
        </ul>
      {/if}
      <div class="options">
        <!-- For a group only the color of a preset counts, not its name. -->
        <ColorPicker color={shownColor} preset={group ? null : preset} align="left" onpick={pick} />
        <label><input type="checkbox" bind:checked={group} /> {t.group(preview.name)}</label>
        <label><input type="checkbox" bind:checked={includePast} /> {t.includePast}</label>
        <label><input type="checkbox" bind:checked={standardReminders} /> {t.standardReminders}</label>
        <p class="muted">{t.remindersHint}</p>
      </div>
    {:else}
      <form id="calendar-source" onsubmit={read}>
        <label for="calendar-text">{t.source}</label>
        <textarea id="calendar-text" rows="5" bind:value={source} bind:this={box} placeholder={t.placeholder}></textarea>
      </form>
      {#if groups.length}
        <h3>{t.imported}</h3>
        <ul>
          {#each groups as g (g.id)}
            <li class="group">
              <span><strong>{g.name}</strong> <span class="muted">{t.entries(g.count)}</span></span>
              {#if deleting === g.id}
                <span class="muted">{t.deleteWarning}</span>
                <span class="confirm">
                  <button onclick={() => (deleting = "")} disabled={busy}>{i18n.t.common.cancel}</button>
                  <button onclick={() => remove(g.id)} disabled={busy}>{t.deleteForGood}</button>
                </span>
              {:else}
                <span class="confirm">
                  {#if g.linked}
                    <button aria-label={t.refreshNamed(g.name)} onclick={() => refresh(g.id)} disabled={busy}>{t.refresh}</button>
                  {/if}
                  <button aria-label={t.deleteNamed(g.name)} onclick={() => (deleting = g.id)} disabled={busy}>{t.delete}</button>
                </span>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/if}

    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  </div>

  <div class="buttons">
    {#if done}
      {#if done.ids.length && !undone}
        <button onclick={undo} disabled={busy}>{t.undo}</button>
      {/if}
      <button onclick={onclose}>{t.close}</button>
    {:else if preview}
      <button onclick={() => ((preview = undefined), (problem = ""))} disabled={busy}>{t.back}</button>
      <button onclick={add} disabled={busy || !(count || recolor)}>{recolor ? t.recolor(recolor) : t.add(count)}</button>
    {:else}
      <button onclick={onclose}>{i18n.t.common.cancel}</button>
      <button form="calendar-source" disabled={busy || !source.trim()}>{busy ? t.reading : t.preview}</button>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 20;
    background: var(--color-bg);
    opacity: 0.6;
  }
  .sheet {
    position: fixed;
    z-index: 21;
    top: 50%;
    left: 50%;
    translate: -50% -50%;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    width: min(30rem, 90vw);
    max-height: 85dvh;
    padding: var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
    background: var(--color-surface);
    text-align: start;
  }
  .sheet.phone {
    inset: 0;
    translate: none;
    width: auto;
    max-height: none;
    padding-top: calc(var(--space-4) + var(--safe-top));
    padding-bottom: calc(var(--space-4) + var(--safe-bottom));
    border: 0;
    border-radius: 0;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 0;
    overflow-y: auto;
  }
  /* Scrolled, not squeezed. */
  .body > * {
    flex-shrink: 0;
  }
  h2,
  h3,
  p {
    margin: 0;
  }
  h2 {
    font-size: 1.2rem;
  }
  h3 {
    font-size: 1rem;
  }
  form,
  .options {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
  }
  textarea {
    box-sizing: border-box;
    width: 100%;
    resize: vertical;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    flex-direction: column;
    padding: var(--space-1) 0;
    border-bottom: 1px solid var(--color-border);
    overflow-wrap: anywhere;
  }
  .group {
    gap: var(--space-1);
    align-items: flex-start;
  }
  .confirm {
    display: flex;
    gap: var(--space-2);
  }
  /* Will not be imported. */
  .left {
    opacity: 0.5;
  }
  .buttons {
    display: flex;
    gap: var(--space-2);
    margin-top: auto;
  }
  .buttons button {
    flex: 1;
    min-height: 2.75rem;
  }
</style>
