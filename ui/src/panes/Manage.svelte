<!-- The add forms, as in Layout.png; while something is being edited, its form
     takes their place. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import ItemForm from "../components/ItemForm.svelte";
  import Presets from "../components/Presets.svelte";
  import Trash from "../components/Trash.svelte";
  import { details } from "../format";
  import { closeEdit, view } from "../state.svelte";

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
    <h2>{kind === "task" ? i18n.t.form.editTask : i18n.t.form.editEvent}</h2>
    {#if item.date && !scope}
      <p><strong>{item.title}</strong> <span class="muted">{details(item)}</span></p>
      <p>{i18n.t.manage.repeats}</p>
      <div class="choice">
        <button onclick={() => (scope = "date")}>{i18n.t.manage.onlyThis}</button>
        <button onclick={() => (scope = "all")}>{i18n.t.manage.all}</button>
        <button onclick={closeEdit}>{i18n.t.common.cancel}</button>
      </div>
    {:else}
      {#if item.date}<p class="muted">{scope === "date" ? i18n.t.manage.onlyThis : i18n.t.manage.all}</p>{/if}
      <ItemForm editing={view.editing} scope={scope ?? "all"} />
    {/if}
  {/key}
  </section>
{/if}

<!-- Stays mounted, so that editing something does not empty a half filled form. -->
<div hidden={!!view.editing}>
  <section>
    <h2>{i18n.t.lists.tasks}</h2>
    <ItemForm adds="task" />
  </section>
  <section>
    <h2>{i18n.t.lists.events}</h2>
    <ItemForm adds="event" />
  </section>
  <section>
    <Presets />
  </section>
  <section>
    <Trash />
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
