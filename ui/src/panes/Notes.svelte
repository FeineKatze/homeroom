<!-- The notes, and the one that is open. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { NoteInfo } from "../api";
  import ColorPicker from "../components/ColorPicker.svelte";
  import Icon from "../components/Icon.svelte";
  import NoteEditor from "../components/NoteEditor.svelte";
  import { layout } from "../layout.svelte";
  import { onBack } from "../platform/back";
  import { act, app, view } from "../state.svelte";

  let selected = $state<string>();
  let showDeleted = $state(false);
  /** The note just made, so that typing can start at once. */
  let fresh = $state<string>();
  /** Clicked once, and waiting for the second. */
  let armed = $state(false);

  /** On a phone: what the list is narrowed to. */
  let search = $state("");

  const all = $derived(showDeleted ? app.deletedNotes : app.notes);
  const listed = $derived.by(() => {
    const words = search.trim().toLowerCase();
    return words ? all.filter((n) => `${n.name ?? ""} ${n.preview}`.toLowerCase().includes(words)) : all;
  });
  const note = $derived(all.find((n) => n.id === selected));

  const title = (n: NoteInfo) => n.name ?? (n.preview || i18n.t.notes.empty);

  async function add() {
    showDeleted = false;
    await act(async (c) => {
      fresh = await c.addNote(null, null, null);
      selected = fresh;
    });
  }

  function choose(id: string) {
    selected = id;
    fresh = undefined;
    armed = false;
  }

  function purge(id: string) {
    if (!armed) armed = true;
    else void act((c) => c.purgeNote(id));
  }

  function trash(id: string) {
    void act((c) => c.deleteNote(id));
  }

  async function restore(id: string) {
    await act((c) => c.restoreNote(id));
    showDeleted = false;
  }

  /** The back button leaves a note, then the deleted ones. */
  function leave() {
    if (note) selected = undefined;
    else showDeleted = false;
  }

  $effect(() => {
    if (layout.phone && view.left === "notes" && (note || showDeleted)) return onBack(leave);
  });
</script>

{#snippet opened(note: NoteInfo)}
  {#if showDeleted}
    <p><strong>{title(note)}</strong></p>
    <p class="muted">{note.preview}</p>
    <div class="bar">
      <button onclick={() => restore(note.id)}>{i18n.t.notes.restore}</button>
      <button class="danger" onclick={() => purge(note.id)} onblur={() => (armed = false)}>
        {armed ? i18n.t.notes.confirmPurge : i18n.t.notes.purge}
      </button>
    </div>
  {:else}
    {#key note.id}
      <div class="bar">
        <input
          aria-label={i18n.t.notes.name}
          placeholder={i18n.t.common.nameOptional}
          value={note.name ?? ""}
          onchange={(e) => {
            const [id, name] = [note.id, e.currentTarget.value];
            void act((c) => c.updateNote(id, name, null, null));
          }}
        />
        <ColorPicker
          color={note.color}
          preset={note.preset}
          onpick={(color, preset) => {
            const id = note.id;
            void act((c) => c.updateNote(id, null, color, preset));
          }}
        />
        <button class="danger" title={i18n.t.notes.trashHint} onclick={() => trash(note.id)}>{i18n.t.notes.trash}</button>
      </div>
      <NoteEditor id={note.id} focus={note.id === fresh} />
    {/key}
  {/if}
{/snippet}

{#snippet rows()}
  <ul>
    {#each listed as n (n.id)}
      <li style:--bar={n.color}>
        <button aria-current={n.id === selected} onclick={() => choose(n.id)}>
          <span>{title(n)}</span>
          {#if n.name && n.preview}<span class="muted">{n.preview}</span>{/if}
        </button>
      </li>
    {:else}
      <li class="muted empty">
        {search.trim() ? i18n.t.notes.noMatch : showDeleted ? i18n.t.notes.noneDeleted : i18n.t.notes.none}
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet deletedToggle()}
  <button
    aria-pressed={showDeleted}
    onclick={() => {
      showDeleted = !showDeleted;
      selected = undefined;
    }}
  >
    {showDeleted ? i18n.t.notes.back : i18n.t.notes.deleted(app.deletedNotes.length)}
  </button>
{/snippet}

{#if layout.phone}
  <div class="phone">
    {#if note}
      <div class="top">
        <button class="icon" aria-label={i18n.t.phone.back} onclick={() => (selected = undefined)}><Icon name="back" /></button>
      </div>
      <div class="open">{@render opened(note)}</div>
    {:else}
      <div class="search">
        <input type="search" bind:value={search} placeholder={i18n.t.notes.search} aria-label={i18n.t.notes.search} />
      </div>
      <nav aria-label={i18n.t.notes.list}>
        {@render rows()}
        {@render deletedToggle()}
      </nav>
      {#if !showDeleted}
        <button class="add" aria-label={i18n.t.notes.newLabel} onclick={add}><Icon name="plus" size="1.8em" /></button>
      {/if}
    {/if}
  </div>
{:else}

  <div class="notes">
    <nav aria-label={i18n.t.notes.list}>
      <button onclick={add}>{i18n.t.notes.new}</button>
      {@render rows()}
      {@render deletedToggle()}
    </nav>

    <div class="open">
      {#if !note}
        <p class="muted">{listed.length ? i18n.t.notes.choose : ""}</p>
      {:else}
        {@render opened(note)}
      {/if}
    </div>
  </div>
{/if}

<style>
  .notes {
    display: grid;
    grid-template-columns: minmax(8rem, 13rem) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    height: 100%;
  }
  nav,
  .open {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-height: 0;
    padding: var(--space-3);
  }
  nav {
    border-right: 1px solid var(--color-border);
  }
  ul {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  li {
    padding-left: 4px;
    border-bottom: 1px solid var(--color-border);
  }
  li button {
    display: flex;
    flex-direction: column;
    width: 100%;
    border: 0;
    border-radius: 0;
    background: none;
    text-align: left;
  }
  li button[aria-current="true"] {
    background: var(--color-surface);
    font-weight: 600;
  }
  li span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .empty {
    border: 0;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .bar input {
    flex: 1;
    min-width: 8rem;
  }
  .danger:hover {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }

  /* On a phone: a list or a note, a screen each. */
  .phone {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .phone .search {
    padding: var(--space-3) var(--space-4) var(--space-2);
  }
  .phone .search input {
    width: 100%;
  }
  .phone nav {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: 0 var(--space-4);
    /* Room to scroll the last row clear of the + button. */
    padding-bottom: 6rem;
    overflow-y: auto;
    border: 0;
  }
  .phone ul {
    flex: none;
    overflow: visible;
  }
  .phone li button {
    min-height: 3.5rem;
    justify-content: center;
  }
  .phone nav > button {
    min-height: 2.75rem;
  }
  .phone .top {
    padding: var(--space-1) var(--space-2) 0;
  }
  .icon {
    display: grid;
    place-content: center;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border-color: transparent;
    background: none;
  }
  .phone .open {
    flex: 1;
    padding-top: var(--space-1);
  }
  .phone .bar button,
  .phone .bar input {
    min-height: 2.75rem;
  }
  .add {
    position: absolute;
    right: var(--space-4);
    bottom: var(--space-4);
    display: grid;
    place-content: center;
    width: 3.5rem;
    height: 3.5rem;
    padding: 0;
    border-radius: var(--radius-round);
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
</style>
