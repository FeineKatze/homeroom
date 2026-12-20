<!-- The reminders that are due, across the top. It also hands the coming ones to
     the system, where that can ring them with the app closed. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";

  import { createAlarms } from "../alarms";
  import { details } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { alarmSystem, notify } from "../platform/notify";
  import { dueReminders, nextReminderAt, remindAt, reminderKey, storeTold, toldStored } from "../reminders";
  import { app } from "../state.svelte";

  let now = $state(Date.now());
  const alarms = createAlarms(alarmSystem);
  const dismissed = new SvelteSet<string>();
  const told = toldStored();
  const due = $derived(
    app.reminders ? dueReminders([...app.due, ...app.events.items], now).filter((e) => !dismissed.has(reminderKey(e))) : [],
  );

  $effect(() => {
    for (const event of due) {
      const key = reminderKey(event);
      if (told.includes(key)) continue;
      told.push(key);
      storeTold(told);
      // The system rings what was handed to it.
      const at = event.when && remindAt(event.when, event.remind);
      if (at && alarms.handed(key, at)) continue;
      void notify(event.title, details(event));
    }
  });

  // Newly read events are checked against the time they arrive at.
  $effect(() => {
    void [app.events, app.due];
    now = Date.now();
  });

  $effect(() => {
    // Before everything is read, an empty list would cancel what is set.
    if (app.status !== "ready") return;
    void alarms.sync(app.reminders ? [...app.due, ...app.events.items] : [], details);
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
    {#each due as event (reminderKey(event))}
      <li>
        <span>{i18n.t.reminders.due(event.title, details(event))}</span>
        <button aria-label={i18n.t.reminders.dismiss} onclick={() => dismissed.add(reminderKey(event))}>✕</button>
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
