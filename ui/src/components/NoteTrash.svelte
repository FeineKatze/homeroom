<!-- "Recently deleted" for notes, like the one for tasks and events. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { NoteInfo } from "../api";
  import { act, app } from "../state.svelte";

  /** Clicked once, and waiting for the second. */
  let armed = $state<string>();

  const title = (n: NoteInfo) => n.name ?? (n.preview || i18n.t.notes.empty);

  function purge(id: string) {
    if (armed !== id) armed = id;
    else void act((c) => c.purgeNote(id));
  }
</script>

<details>
  <summary>{i18n.t.trash.heading(app.deletedNotes.length)}</summary>
  {#if app.trashDays}<p class="muted small">{i18n.t.trash.emptied(app.trashDays)}</p>{/if}
  <ul>
    {#each app.deletedNotes as n (n.id)}
      <li style:--bar={n.color}>
        <div class="text">
          <span>{title(n)}</span>
          {#if n.name && n.preview}<span class="muted small">{n.preview}</span>{/if}
        </div>
        <button aria-label={i18n.t.trash.restoreLabel(title(n))} onclick={() => act((c) => c.restoreNote(n.id))}>
          {i18n.t.notes.restore}
        </button>
        <button
          class="purge"
          aria-label={i18n.t.trash.purgeLabel(title(n))}
          onclick={() => purge(n.id)}
          onblur={() => (armed = undefined)}>{armed === n.id ? i18n.t.item.sure : i18n.t.notes.purge}</button
        >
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
  .text {
    flex: 1;
    min-width: 8rem;
    display: flex;
    flex-direction: column;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 0.9em;
  }
  .purge:hover:not(:disabled) {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
</style>
