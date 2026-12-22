<!-- "Recently deleted" for notes, like the one for tasks and events. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { NoteInfo } from "../api";
  import { act, app, hideAllDeletedNotes, hideDeletedNote } from "../state.svelte";

  const ALL = "all";
  /** Clicked once, and waiting for the second. */
  let armed = $state<string>();

  const title = (n: NoteInfo) => n.name ?? (n.preview || i18n.t.notes.empty);

  function purgeAll() {
    if (armed !== ALL) armed = ALL;
    else {
      armed = undefined;
      hideAllDeletedNotes();
      void act((c) => c.emptyTrash(true), "notes");
    }
  }

  function purge(id: string) {
    if (armed !== id) armed = id;
    else {
      hideDeletedNote(id);
      void act((c) => c.purgeNote(id), "notes");
    }
  }
</script>

<details>
  <summary>{i18n.t.trash.heading(app.deletedNotes.length)}</summary>
  {#if app.trashDays}<p class="muted small">{i18n.t.trash.emptied(app.trashDays)}</p>{/if}
  {#if app.deletedNotes.length}
    <button class="purge all" onclick={purgeAll} onblur={() => (armed = undefined)}>
      {armed === ALL ? i18n.t.item.sure : i18n.t.trash.purgeAll}
    </button>
  {/if}
  <ul>
    {#each app.deletedNotes as n (n.id)}
      <li style:--bar={n.color}>
        <div class="text">
          <span>{title(n)}</span>
          {#if n.name && n.preview}<span class="muted small">{n.preview}</span>{/if}
        </div>
        <div class="actions">
          <button aria-label={i18n.t.trash.restoreLabel(title(n))} onclick={() => {
              hideDeletedNote(n.id);
              void act((c) => c.restoreNote(n.id), "notes");
            }}>
            {i18n.t.notes.restore}
          </button>
          <button
            class="purge"
            aria-label={i18n.t.trash.purgeLabel(title(n))}
            onclick={() => purge(n.id)}
            onblur={() => (armed = undefined)}>{armed === n.id ? i18n.t.item.sure : i18n.t.notes.purge}</button
          >
        </div>
      </li>
    {:else}
      <li class="muted">{i18n.t.notes.noneDeleted}</li>
    {/each}
  </ul>
</details>

<style>
  summary {
    cursor: pointer;
    min-height: 2.75rem;
    display: flex;
    align-items: center;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) 0 var(--space-2) calc(var(--space-2) + 4px);
    border-bottom: 1px solid var(--color-border);
  }
  /* Always on a line of their own, so that "Sure?" does not move them. */
  .actions {
    flex: 1 1 100%;
    display: flex;
    gap: var(--space-2);
  }
  .actions button {
    flex: 1;
  }
  .text {
    flex: 1 1 100%;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 0.9em;
  }
  .all {
    width: 100%;
    margin-top: var(--space-2);
  }
  .purge:hover:not(:disabled) {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
</style>
