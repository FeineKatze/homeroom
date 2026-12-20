<!-- The notes, and the one that is open. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { NoteInfo } from "../api";
  import ColorPicker from "../components/ColorPicker.svelte";
  import Icon from "../components/Icon.svelte";
  import NoteEditor from "../components/NoteEditor.svelte";
  import NoteTrash from "../components/NoteTrash.svelte";
  import { layout } from "../layout.svelte";
  import { onBack } from "../platform/back";
  import { act, app, hideNote, view } from "../state.svelte";

  let selected = $state<string>();
  /** The note just made, so that typing can start at once. */
  let fresh = $state<string>();
  /** On a phone: what the list is narrowed to. */
  let search = $state("");

  const listed = $derived.by(() => {
    const words = search.trim().toLowerCase();
    return words
      ? app.notes.filter((n) => `${n.name ?? ""} ${n.preview}`.toLowerCase().includes(words))
      : app.notes;
  });
  const note = $derived(app.notes.find((n) => n.id === selected));

  const title = (n: NoteInfo) => n.name ?? (n.preview || i18n.t.notes.empty);

  async function add() {
    await act(async (c) => {
      fresh = await c.addNote(null, null, null);
      selected = fresh;
    }, "notes");
  }

  function choose(id: string) {
    selected = id;
    fresh = undefined;
  }

  function trash(id: string) {
    hideNote(id);
    void act((c) => c.deleteNote(id), "notes");
  }

  /** A new note that nothing was written in is not kept, not even in the trash. */
  function discard(id: string) {
    const kept = app.notes.find((n) => n.id === id);
    if (kept?.name) return;
    void act(async (c) => {
      await c.deleteNote(id);
      await c.purgeNote(id);
    }, "notes");
  }

  $effect(() => {
    if (layout.phone && view.left === "notes" && note) return onBack(() => (selected = undefined));
  });
</script>

{#snippet opened(note: NoteInfo)}
  {#key note.id}
    <div class="bar">
      <input
        aria-label={i18n.t.notes.name}
        placeholder={i18n.t.common.nameOptional}
        value={note.name ?? ""}
        onchange={(e) => {
          const [id, name] = [note.id, e.currentTarget.value];
          void act((c) => c.updateNote(id, name, null, null), "notes");
        }}
      />
      <ColorPicker
        color={note.color}
        preset={note.preset}
        onpick={(color, preset) => {
          const id = note.id;
          void act((c) => c.updateNote(id, null, color, preset), "notes");
        }}
      />
      <button class="danger" title={i18n.t.notes.trashHint} onclick={() => trash(note.id)}>{i18n.t.notes.trash}</button>
    </div>
    <NoteEditor id={note.id} focus={note.id === fresh} ondiscard={() => discard(note.id)} />
  {/key}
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
      <li class="muted empty">{search.trim() ? i18n.t.notes.noMatch : i18n.t.notes.none}</li>
    {/each}
  </ul>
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
        <NoteTrash />
      </nav>
      <button class="add" aria-label={i18n.t.notes.newLabel} onclick={add}><Icon name="plus" size="1.8em" /></button>
    {/if}
  </div>
{:else}
  <div class="notes">
    <nav aria-label={i18n.t.notes.list}>
      <button onclick={add}>{i18n.t.notes.new}</button>
      {@render rows()}
      <NoteTrash />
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
    overflow-y: auto;
  }
  ul {
    flex: none;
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
    /* The color button as tall as the name and Trash beside it. */
    align-items: stretch;
    gap: var(--space-2);
  }
  .bar :global(.picker > button) {
    height: 100%;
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
    padding: 0 var(--space-4);
    /* Room to scroll the last row clear of the + button. */
    padding-bottom: 6rem;
    border: 0;
  }
  .phone li button {
    min-height: 3.5rem;
    justify-content: center;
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
