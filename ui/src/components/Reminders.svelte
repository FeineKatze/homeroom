<!-- The reminders that are due, across the top, and as system notifications. On
     Android the core does the latter, so that they ring with the app closed. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";

  import { canSyncInBackground as android } from "../backgroundSync";
  import { details } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { notify } from "../platform/notify";
  import {
    dismissedStored,
    dueReminders,
    nextReminderAt,
    storeDismissed,
    storeTold,
    toldStored,
  } from "../reminders";
  import { app } from "../state.svelte";

  let now = $state(Date.now());
  const dismissed = new SvelteSet<string>(dismissedStored());
  const told = toldStored();
  function dismiss(key: string) {
    dismissed.add(key);
    storeDismissed([...dismissed]);
  }

  const due = $derived(
    app.reminders ? dueReminders([...app.due, ...app.events.items], now).filter((r) => !dismissed.has(r.key)) : [],
  );

  $effect(() => {
    for (const { item, key } of due) {
      if (told.includes(key)) continue;
      told.push(key);
      storeTold(told);
      if (!android()) void notify(item.title, details(item));
    }
  });

  // Newly read events are checked against the time they arrive at.
  $effect(() => {
    void [app.events, app.due];
    now = Date.now();
  });

  // Wake for the next one on time. The steady check below stays for a clock
  // that jumped, as after the computer slept.
  $effect(() => {
    const next = app.reminders ? nextReminderAt([...app.due, ...app.events.items], now) : undefined;
    if (next === undefined) return;
    // A timer cannot wait longer than 24 days; the steady check covers the rest.
    const timer = setTimeout(() => (now = Date.now()), Math.min(next - Date.now(), 60 * 60_000));
    return () => clearTimeout(timer);
  });

  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 20_000);
    return () => clearInterval(timer);
  });
</script>

{#if due.length}
  <ul role="status">
    {#each due as { item, key } (key)}
      <li>
        <span>{i18n.t.reminders.due(item.title, details(item))}</span>
        <button aria-label={i18n.t.reminders.dismiss} onclick={() => dismiss(key)}>✕</button>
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
