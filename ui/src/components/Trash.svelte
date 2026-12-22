<!-- "Recently deleted": tasks, events and single dates of series. -->
<script lang="ts">
  import type { Trashed } from "../api";
  import { details } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { act, app, hideAllTrashed, hideTrashed } from "../state.svelte";

  const ALL = "all";
  /** Clicked once, and waiting for the second. */
  let armed = $state<string>();

  const key = (t: Trashed) => `${t.item.id}/${t.item.date}`;

  function restore({ item: { id, date } }: Trashed) {
    hideTrashed(id, date);
    void act((c) => (date ? c.restoreOccurrence(id, date) : c.restoreItem(id)), "items");
  }

  function purgeAll() {
    if (armed !== ALL) armed = ALL;
    else {
      armed = undefined;
      hideAllTrashed();
      void act((c) => c.emptyTrash(false), "items");
    }
  }

  function purge(id: string) {
    if (armed !== id) armed = id;
    else {
      hideTrashed(id);
      void act((c) => c.purgeItem(id), "items");
    }
  }
</script>

<details>
  <summary>{i18n.t.trash.heading(app.trash.length)}</summary>
  {#if app.trashDays}<p class="muted small">{i18n.t.trash.emptied(app.trashDays)}</p>{/if}
  {#if app.trash.some((t) => !t.item.date)}
    <button class="purge all" onclick={purgeAll} onblur={() => (armed = undefined)}>
      {armed === ALL ? i18n.t.item.sure : i18n.t.trash.purgeAll}
    </button>
  {/if}
  <ul>
    {#each app.trash as t (key(t))}
      <li style:--bar={t.item.color}>
        <div class="text">
          <span>{t.item.title}</span>
          <span class="muted small">
            {[t.kind === "task" ? i18n.t.trash.task : i18n.t.trash.event, t.item.date ? i18n.t.trash.oneDate : "", details(t.item)]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </div>
        <div class="actions">
          <button aria-label={i18n.t.trash.restoreLabel(t.item.title)} onclick={() => restore(t)}>
            {i18n.t.notes.restore}
          </button>
          {#if !t.item.date}
            <button
              class="purge"
              aria-label={i18n.t.trash.purgeLabel(t.item.title)}
              onclick={() => purge(t.item.id)}
              onblur={() => (armed = undefined)}>{armed === t.item.id ? i18n.t.item.sure : i18n.t.notes.purge}</button
            >
          {/if}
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
  }
  ul {
    margin-top: var(--space-2);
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
