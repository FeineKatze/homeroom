<!-- The phone's frame: a top bar, one pane at a time, and tabs along the bottom.
     What is in the top bar (at first Devices and Settings) is one tap away; it,
     adding and editing take the whole screen, and Android's back button closes them. Panes stay
     mounted, so that switching away from a half filled form does not empty it. -->
<script lang="ts">
  import { i18n } from "./i18n/index.svelte";

  import GearIcon from "./components/GearIcon.svelte";
  import Icon from "./components/Icon.svelte";
  import Reminders from "./components/Reminders.svelte";
  import UntisOffer from "./extras/untis/UntisOffer.svelte";
  import Warnings from "./components/Warnings.svelte";
  import Calendar from "./panes/Calendar.svelte";
  import Devices from "./panes/Devices.svelte";
  import Manage from "./panes/Manage.svelte";
  import Notes from "./panes/Notes.svelte";
  import Settings from "./panes/Settings.svelte";
  import Start from "./panes/Start.svelte";
  import WebUntis from "./extras/untis/WebUntis.svelte";
  import { layout } from "./layout.svelte";
  import { onBack } from "./platform/back";
  import { app, closeEdit, shown, startAdd, view } from "./state.svelte";
  import { arrangement, available, type TabId } from "./tabs.svelte";

  const t = $derived(i18n.t);
  const all = $derived({
    lists: { title: t.phone.tasks, hint: t.tabs.lists.hint, icon: "list" as const, pane: Start, flush: true },
    calendar: { ...t.tabs.calendar, icon: "calendar" as const, pane: Calendar, flush: true },
    webuntis: { ...t.tabs.webuntis, icon: "grid" as const, pane: WebUntis, flush: true },
    notes: { ...t.tabs.notes, icon: "note" as const, pane: Notes, flush: true },
    devices: { ...t.tabs.devices, icon: "devices" as const, pane: Devices, flush: false },
    settings: { ...t.tabs.settings, icon: undefined, pane: Settings, flush: false },
    manage: { title: manageTitle(), hint: "", icon: undefined, pane: Manage, flush: true },
  });
  const there = (ids: readonly TabId[]) => available(ids, !!app.untis).map((id) => ({ id, ...all[id] }));
  /** Along the bottom. */
  const bottom = $derived(there(arrangement(true).first));
  /** Opened from the top bar, and left with the back arrow; so is adding. */
  const top = $derived(there(arrangement(true).second));
  const panes = $derived([...bottom, ...top, ...there(["manage"])]);

  function manageTitle() {
    if (!view.editing) return t.phone.add;
    return view.editing.kind === "task" ? t.form.editTask : t.form.editEvent;
  }

  const current = $derived(shown("left"));
  const isCovering = $derived(!bottom.some((p) => p.id === current));
  const title = $derived(panes.find((p) => p.id === current)?.title);

  /** The bottom tab that was open last: where the back arrow leads. */
  let home = $state<string>();
  $effect(() => {
    if (bottom.some((p) => p.id === current)) home = current;
  });

  function back() {
    if (view.editing) closeEdit();
    else view.left = home;
  }

  /** Pressing the button of what is open closes it again. */
  function toggle(id: string) {
    if (current === id) back();
    else view.left = id;
  }

  $effect(() => {
    if (isCovering) return onBack(back);
  });
</script>

<div class="frame">
  <Warnings />
  <Reminders />
  <UntisOffer />
  <header>
    {#if isCovering}
      <button class="icon" aria-label={t.phone.back} onclick={back}><Icon name="back" /></button>
    {/if}
    <h1>{title}</h1>
    {#if !isCovering}
      {#each top as p (p.id)}
        <button class="icon" aria-label={p.title} title={p.hint} onclick={() => toggle(p.id)}>
          {#if p.icon}<Icon name={p.icon} />{:else}<GearIcon />{/if}
        </button>
      {/each}
    {/if}
  </header>

  <div class="panes">
    {#each panes as p (p.id)}
      <div
        class="pane"
        class:flush={p.flush}
        role="tabpanel"
        id="pane-{p.id}"
        aria-label={p.title}
        hidden={p.id !== current}
      >
        <p.pane />
      </div>
    {/each}
    {#if current === "lists" && !layout.typing}
      <button class="add" aria-label={t.phone.addLabel} onclick={startAdd}><Icon name="plus" size="1.8em" /></button>
    {/if}
  </div>

  <!-- Not above the keyboard: the room is needed for what is typed. -->
  {#if !layout.typing}
  <div class="bar" role="tablist" aria-label={t.phone.sections}>
    {#each bottom as p (p.id)}
      <button
        role="tab"
        aria-selected={p.id === current}
        aria-controls="pane-{p.id}"
        onclick={() => (view.left = p.id)}
      >
        {#if p.icon}<Icon name={p.icon} />{:else}<GearIcon />{/if}
        {p.title}
      </button>
    {/each}
  </div>
  {/if}
</div>

<style>
  /* Fixed to what is visible, so that the page cannot slide under the
     keyboard or the status bar. */
  .frame {
    position: fixed;
    top: calc(var(--app-top, 0px) + var(--safe-top));
    left: var(--safe-left);
    right: var(--safe-right);
    display: flex;
    flex-direction: column;
    height: calc(var(--app-height, 100dvh) - var(--safe-top) - var(--safe-bottom));
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    min-height: 3.25rem;
    padding: 0 var(--space-2) 0 var(--space-4);
    border-bottom: 1px solid var(--color-border);
  }
  header:has(> button:first-child) {
    padding-left: var(--space-2);
  }
  h1 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 1.3rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .icon {
    flex: none;
    display: grid;
    place-content: center;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border-color: transparent;
    background: none;
  }
  @media (hover: hover) {
    .icon:hover {
      background: var(--color-hover);
      border-color: transparent;
    }
  }
  .panes {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .pane {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--space-4);
  }
  .pane[hidden] {
    display: none;
  }
  .pane.flush {
    padding: 0;
  }
  .add {
    position: absolute;
    right: var(--space-4);
    bottom: var(--space-4);
    display: grid;
    place-content: center;
    width: 3.5rem;
    height: 3.5rem;
    padding: 0;
    border-radius: var(--radius-round);
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
  .bar {
    display: flex;
    border-top: 1px solid var(--color-border);
    background: var(--color-surface);
  }
  .bar button {
    flex: 1;
    min-width: 0;
    min-height: 3.75rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    padding: var(--space-1);
    border: 0;
    border-radius: 0;
    background: none;
    color: var(--color-muted);
    font-size: 0.8rem;
  }
  /* The chosen tab is marked by itself, not by where the last tap left the pointer. */
  .bar button[aria-selected="true"] {
    background: var(--color-hover);
    color: var(--color-accent);
    font-weight: 600;
  }
  @media (hover: hover) {
    .bar button:hover {
      background: var(--color-hover);
    }
  }
</style>
