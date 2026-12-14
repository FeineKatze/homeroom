<!-- The add forms, as in Layout.png; while something is being edited, its form
     takes their place. -->
<script lang="ts">
  import ItemForm from "../components/ItemForm.svelte";
  import Presets from "../components/Presets.svelte";
  import { details } from "../format";
  import { view } from "../state.svelte";

  let scope = $state<"date" | "all">();

  // Every newly opened item is asked about anew.
  $effect.pre(() => {
    void view.editing;
    scope = undefined;
  });
</script>

{#if view.editing}
  <section>
  {#key view.editing}
    {@const { item, kind } = view.editing}
    <h2>Edit {kind}</h2>
    {#if item.date && !scope}
      <p><strong>{item.title}</strong> <span class="muted">{details(item)}</span></p>
      <p>It repeats. What should change?</p>
      <div class="choice">
        <button onclick={() => (scope = "date")}>Only this date</button>
        <button onclick={() => (scope = "all")}>All dates</button>
        <button onclick={() => (view.editing = undefined)}>Cancel</button>
      </div>
    {:else}
      {#if item.date}<p class="muted">{scope === "date" ? "Only this date" : "All dates"}</p>{/if}
      <ItemForm editing={view.editing} scope={scope ?? "all"} />
    {/if}
  {/key}
  </section>
{/if}

<!-- Stays mounted, so that editing something does not empty a half filled form. -->
<div hidden={!!view.editing}>
  <section>
    <h2>Tasks</h2>
    <ItemForm adds="task" />
  </section>
  <section>
    <h2>Events</h2>
    <ItemForm adds="event" />
  </section>
  <section>
    <Presets />
  </section>
</div>

<style>
  section {
    padding: var(--space-3) var(--space-4);
  }
  section + section {
    border-top: 2px solid var(--color-border);
  }
  h2,
  p {
    margin-bottom: var(--space-2);
  }
  .choice {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
