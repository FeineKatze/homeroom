<!-- The frame: warnings, then two panels that switch tabs on their own. -->
<script lang="ts">
  import { i18n } from "./i18n/index.svelte";
  import { onMount } from "svelte";

  import GearIcon from "./components/GearIcon.svelte";
  import Reminders from "./components/Reminders.svelte";
  import Tabs from "./components/Tabs.svelte";
  import UntisOffer from "./components/UntisOffer.svelte";
  import Warnings from "./components/Warnings.svelte";
  import Phone from "./Phone.svelte";
  import Calendar from "./panes/Calendar.svelte";
  import Devices from "./panes/Devices.svelte";
  import Manage from "./panes/Manage.svelte";
  import Notes from "./panes/Notes.svelte";
  import Settings from "./panes/Settings.svelte";
  import TasksEvents from "./panes/TasksEvents.svelte";
  import WebUntis from "./panes/WebUntis.svelte";
  import { layout } from "./layout.svelte";
  import { startingTab } from "./startTab.svelte";
  import { limitWindowSize } from "./platform/window";
  import { app, retry, start, view } from "./state.svelte";

  const left = $derived([
    { id: "manage", ...i18n.t.tabs.manage, pane: Manage, flush: true },
    { id: "calendar", ...i18n.t.tabs.calendar, pane: Calendar, flush: true },
    { id: "webuntis", ...i18n.t.tabs.webuntis, pane: WebUntis, flush: true },
    { id: "notes", ...i18n.t.tabs.notes, pane: Notes, flush: true },
    { id: "settings", ...i18n.t.tabs.settings, pane: Settings, icon: GearIcon },
  ]);
  const right = $derived([
    { id: "lists", ...i18n.t.tabs.lists, pane: TasksEvents, flush: true },
    { id: "devices", ...i18n.t.tabs.devices, pane: Devices },
  ]);

  // The panes of one layout are not all in the other: start over there.
  $effect(() => {
    const own = layout.phone
      ? ["lists", "calendar", "webuntis", "notes", "manage", "devices", "settings"]
      : ["manage", "calendar", "webuntis", "notes", "settings"];
    if (view.left && !own.includes(view.left)) view.left = undefined;
  });

  // What the calendar asked to be added is forgotten once Manage is left.
  $effect(() => {
    if ((view.left ?? "manage") !== "manage") view.adding = undefined;
  });

  onMount(() => {
    void limitWindowSize();
    const stop = start();
    // After `start`, which forgets what an earlier run had open.
    view.left = startingTab(layout.phone);
    return stop;
  });
</script>

{#if app.status === "ready" && layout.phone}
  <Phone />
{:else if app.status === "ready"}
  <div class="frame">
    <Warnings />
    <Reminders />
    <UntisOffer />
    <main>
      <Tabs label={i18n.t.app.planning} tabs={left} bind:chosen={view.left} />
      <Tabs label={i18n.t.app.overview} tabs={right} />
    </main>
  </div>
{:else if app.status === "failed"}
  <div class="message">
    <h1>{i18n.t.app.cannotOpen}</h1>
    <p role="alert">{app.error?.message}</p>
    <button onclick={retry}>{i18n.t.app.tryAgain}</button>
  </div>
{:else}
  <p class="message">{i18n.t.app.loading}</p>
{/if}

<style>
  .frame {
    display: flex;
    flex-direction: column;
    height: calc(100dvh - var(--safe-top) - var(--safe-bottom));
  }
  main {
    flex: 1;
    min-height: 0;
    display: grid;
    /* Roughly the proportions of the sketch. */
    grid-template-columns: minmax(0, 8fr) minmax(0, 5fr);
    grid-template-rows: minmax(0, 1fr);
  }
  main > :global(section:first-child) {
    border-right: 2px solid var(--color-border);
  }
  .message {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-6) var(--space-4);
    text-align: center;
  }
</style>
