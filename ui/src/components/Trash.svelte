<!-- "Recently deleted": tasks, events and single dates of series. -->
<script lang="ts">
  import type { Trashed } from "../api";
  import { details } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { act, app } from "../state.svelte";

  /** Clicked once, and waiting for the second. */
  let armed = $state<string>();

  const key = (t: Trashed) => `${t.item.id}/${t.item.date}`;

  function restore({ item: { id, date } }: Trashed) {
    void act((c) => (date ? c.restoreOccurrence(id, date) : c.restoreItem(id)));
  }

  function purge(id: string) {
    if (armed !== id) armed = id;
    else void act((c) => c.purgeItem(id));
  }
</script>

<details>
  <summary>{i18n.t.trash.heading(app.trash.length)}</summary>
  {#if app.trashDays}<p class="muted small">{i18n.t.trash.emptied(app.trashDays)}</p>{/if}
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
