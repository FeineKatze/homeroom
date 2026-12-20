<!-- The reminders that are due, across the top. Only while the app is open. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";

  import type { Item } from "../api";
  import { details } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { notify } from "../platform/notify";
  import { dueReminders, storeTold, toldStored } from "../reminders";
  import { app } from "../state.svelte";

  const key = (event: Item) => `${event.id}/${event.date}/${event.when?.utc_ms}`;

  let now = $state(Date.now());
  const dismissed = new SvelteSet<string>();
  const told = toldStored();
  const due = $derived(
    app.reminders ? dueReminders([...app.due, ...app.events.items], now).filter((e) => !dismissed.has(key(e))) : [],
  );

  $effect(() => {
    for (const event of due) {
      if (told.includes(key(event))) continue;
      told.push(key(event));
      storeTold(told);
      void notify(event.title, details(event));
    }
  });

  // Newly read events are checked against the time they arrive at.
  $effect(() => {
    void [app.events, app.due];
    now = Date.now();
  });

  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 20_000);
    return () => clearInterval(timer);
  });
</script>

{#if due.length}
  <ul role="status">
    {#each due as event (key(event))}
      <li>
        <span>{i18n.t.reminders.due(event.title, details(event))}</span>
        <button aria-label={i18n.t.reminders.dismiss} onclick={() => dismissed.add(key(event))}>✕</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--color-accent);
    background: var(--color-surface);
  }
</style>
