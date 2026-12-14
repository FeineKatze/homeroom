<!-- The frame: warnings, then two panels that switch tabs on their own. -->
<script lang="ts">
  import { onMount } from "svelte";

  import GearIcon from "./components/GearIcon.svelte";
  import Tabs from "./components/Tabs.svelte";
  import Warnings from "./components/Warnings.svelte";
  import Calendar from "./panes/Calendar.svelte";
  import Devices from "./panes/Devices.svelte";
  import Manage from "./panes/Manage.svelte";
  import Notes from "./panes/Notes.svelte";
  import Settings from "./panes/Settings.svelte";
  import TasksEvents from "./panes/TasksEvents.svelte";
  import WebUntis from "./panes/WebUntis.svelte";
  import { limitWindowSize } from "./platform/window";
  import { app, retry, start, view } from "./state.svelte";

  const left = [
    { id: "manage", title: "Manage", hint: "Add and edit tasks and events", pane: Manage, flush: true },
    { id: "calendar", title: "Calendar", hint: "Month view of tasks and events", pane: Calendar },
    { id: "webuntis", title: "WebUntis", hint: "Your school timetable", pane: WebUntis },
    { id: "notes", title: "Notes", hint: "Notes shared between your devices", pane: Notes, flush: true },
    { id: "settings", title: "Settings", hint: "Settings", pane: Settings, icon: GearIcon },
  ];
  const right = [
    { id: "lists", title: "Tasks/Events", hint: "Lists of your tasks and events", pane: TasksEvents, flush: true },
    { id: "devices", title: "Devices", hint: "Pair and manage your devices", pane: Devices },
  ];

  onMount(() => {
    void limitWindowSize();
    return start();
  });
</script>

{#if app.status === "ready"}
  <div class="frame">
    <Warnings />
    <main>
      <Tabs label="Planning" tabs={left} bind:chosen={view.left} />
      <Tabs label="Overview" tabs={right} />
    </main>
  </div>
{:else if app.status === "failed"}
  <div class="message">
    <h1>Homeroom cannot open its data</h1>
    <p role="alert">{app.error?.message}</p>
    <button onclick={retry}>Try again</button>
  </div>
{:else}
  <p class="message">Loading…</p>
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
  /* Narrower than the desktop window can get: one panel under the other, until
     the phone has a layout of its own. */
  @media (max-width: 700px) {
    .frame {
      height: auto;
    }
    main {
      display: block;
    }
    main > :global(section:first-child) {
      border-right: 0;
    }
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
