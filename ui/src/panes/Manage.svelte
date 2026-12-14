<!-- The add form; while something is being edited, its form instead. -->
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
{/if}

<!-- Stays mounted, so that editing something does not empty a half filled form. -->
<div hidden={!!view.editing}>
  <ItemForm />
  <Presets />
</div>

<style>
  h2,
  p {
    margin-bottom: var(--space-2);
  }
  .choice {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  div[hidden] {
    display: none;
  }
  div:not(.choice) {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
</style>
