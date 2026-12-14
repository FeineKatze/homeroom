<!-- A row of tabs over the chosen pane. Panes stay mounted, so that switching
     away from a half filled form does not empty it. -->
<script lang="ts">
  import type { Component } from "svelte";

  interface Tab {
    id: string;
    title: string;
    /** Shown when the pointer rests on the tab. */
    hint: string;
    pane: Component;
    /** Shown instead of the title, which then only names the tab. */
    icon?: Component;
    /** The pane lays itself out to the edges and does its own scrolling. */
    flush?: boolean;
  }

  let { label, tabs, chosen = $bindable() }: { label: string; tabs: Tab[]; chosen?: string } = $props();

  const current = $derived(chosen ?? tabs[0]!.id);

  function onkeydown(event: KeyboardEvent) {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step) return;
    const index = tabs.findIndex((t) => t.id === current);
    const next = tabs[(index + step + tabs.length) % tabs.length]!;
    chosen = next.id;
    document.getElementById(`tab-${next.id}`)?.focus();
  }
</script>

<section aria-label={label}>
  <div class="tabs" role="tablist" aria-label={label}>
    {#each tabs as tab (tab.id)}
      <button
        id="tab-{tab.id}"
        role="tab"
        title={tab.hint}
        class:narrow={tab.icon}
        aria-label={tab.icon ? tab.title : undefined}
        aria-selected={tab.id === current}
        aria-controls="pane-{tab.id}"
        tabindex={tab.id === current ? 0 : -1}
        onclick={() => (chosen = tab.id)}
        {onkeydown}
      >
        {#if tab.icon}<tab.icon />{:else}{tab.title}{/if}
      </button>
    {/each}
  </div>
  {#each tabs as tab (tab.id)}
    <div
      class="pane"
      class:flush={tab.flush}
      id="pane-{tab.id}"
      role="tabpanel"
      aria-labelledby="tab-{tab.id}"
      hidden={tab.id !== current}
    >
      <tab.pane />
    </div>
  {/each}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .tabs {
    display: flex;
    border-bottom: 1px solid var(--color-border);
  }
  .tabs button {
    flex: 1;
    min-width: 0;
    padding: var(--space-2);
    border: 0;
    border-radius: 0;
    border-right: 1px solid var(--color-border);
    background: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tabs button.narrow {
    flex: none;
    display: grid;
    place-content: center;
    padding-inline: var(--space-4);
  }
  .tabs button:hover {
    background: var(--color-hover);
    /* Keep the divider; other buttons get an accent border here. */
    border-color: var(--color-border);
  }
  .tabs button:last-child {
    border-right: 0;
  }
  .tabs button:focus-visible {
    outline-offset: -2px;
  }
  .tabs button[aria-selected="true"] {
    background: var(--color-surface);
    box-shadow: inset 0 -2px var(--color-accent);
    font-weight: 600;
  }
  .pane {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--space-4);
  }
  .pane.flush {
    /* A pane that does not scroll parts of itself scrolls as a whole. */
    overflow: auto;
    padding: 0;
  }
</style>
