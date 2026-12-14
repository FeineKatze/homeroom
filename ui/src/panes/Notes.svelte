<!-- The notes, and the one that is open. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { NoteInfo } from "../api";
  import ColorPicker from "../components/ColorPicker.svelte";
  import NoteEditor from "../components/NoteEditor.svelte";
  import { deleting } from "../deleting.svelte";
  import { act, app } from "../state.svelte";

  let selected = $state<string>();
  let showDeleted = $state(false);
  /** The note just made, so that typing can start at once. */
  let fresh = $state<string>();
  /** Clicked once, and waiting for the second. */
  let armed = $state(false);

  const listed = $derived(showDeleted ? app.deletedNotes : app.notes);
  const note = $derived(listed.find((n) => n.id === selected));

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
    if (deleting.twice && !armed) armed = true;
    else void act((c) => c.purgeNote(id));
  }

  function trash(id: string) {
    if (deleting.twice && !armed) {
      armed = true;
      return;
    }
    armed = false;
    void act((c) => c.deleteNote(id));
  }

  async function restore(id: string) {
    await act((c) => c.restoreNote(id));
    showDeleted = false;
  }
</script>

<div class="notes">
  <nav aria-label={i18n.t.notes.list}>
    <button onclick={add}>{i18n.t.notes.new}</button>
    <ul>
      {#each listed as n (n.id)}
        <li style:--bar={n.color}>
          <button aria-current={n.id === selected} onclick={() => choose(n.id)}>
            <span>{title(n)}</span>
            {#if n.name && n.preview}<span class="muted">{n.preview}</span>{/if}
          </button>
        </li>
      {:else}
        <li class="muted empty">{showDeleted ? i18n.t.notes.noneDeleted : i18n.t.notes.none}</li>
      {/each}
    </ul>
    <button
      aria-pressed={showDeleted}
      onclick={() => {
        showDeleted = !showDeleted;
        selected = undefined;
      }}
    >
      {showDeleted ? i18n.t.notes.back : i18n.t.notes.deleted(app.deletedNotes.length)}
    </button>
  </nav>

  <div class="open">
    {#if !note}
      <p class="muted">{listed.length ? i18n.t.notes.choose : ""}</p>
    {:else if showDeleted}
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
          <button
            class="danger"
            title={i18n.t.notes.trashHint}
            onclick={() => trash(note.id)}
            onblur={() => (armed = false)}>{armed ? i18n.t.item.sure : i18n.t.notes.trash}</button
          >
        </div>
        <NoteEditor id={note.id} focus={note.id === fresh} />
      {/key}
    {/if}
  </div>
</div>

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
</style>
