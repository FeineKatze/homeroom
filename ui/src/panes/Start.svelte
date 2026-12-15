<!-- The phone's start screen: open tasks, events and done tasks in one list. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { Item } from "../api";
  import ItemRow from "../components/ItemRow.svelte";
  import Trash from "../components/Trash.svelte";
  import { app, EVENT_DAYS } from "../state.svelte";

  const t = $derived(i18n.t);
  const sections = $derived([
    {
      title: t.lists.tasks,
      kind: "task" as const,
      items: app.tasks.items.filter((i) => !i.done),
      hidden: app.tasks.total - app.tasks.items.length,
      empty: t.lists.noTasks,
    },
    {
      title: t.lists.events,
      kind: "event" as const,
      items: app.events.items,
      hidden: app.events.total - app.events.items.length,
      empty: t.lists.noEvents(EVENT_DAYS),
    },
    { title: t.phone.done, kind: "task" as const, items: app.tasks.items.filter((i) => i.done), hidden: 0, empty: "" },
  ]);

  const key = (item: Item) => `${item.id}/${item.date}`;
</script>

<div class="start">
  {#each sections as s (s.title)}
    {#if s.items.length || s.empty}
      <section aria-label={s.title}>
        <h2>{s.title}</h2>
        {#if s.items.length}
          <ul>
            {#each s.items as item (key(item))}
              <ItemRow {item} kind={s.kind} />
            {/each}
          </ul>
          {#if s.hidden > 0}<p class="muted">{t.lists.more(s.hidden)}</p>{/if}
        {:else}
          <p class="muted">{s.empty}</p>
        {/if}
      </section>
    {/if}
  {/each}
  <section class="trash"><Trash /></section>
</div>

<style>
  .start {
    padding: 0 var(--space-4);
    /* Room to scroll the last row clear of the + button. */
    padding-bottom: 6rem;
  }
  h2 {
    padding: var(--space-4) 0 var(--space-1);
    color: var(--color-muted);
    font-size: 0.85rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .trash {
    margin-top: var(--space-4);
  }
  .trash :global(summary) {
    min-height: 2.75rem;
    display: flex;
    align-items: center;
  }
</style>
