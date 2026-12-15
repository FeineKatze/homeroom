<!-- The add forms, as in Layout.png; while something is being edited, its form
     takes their place. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import ItemForm from "../components/ItemForm.svelte";
  import Presets from "../components/Presets.svelte";
  import Trash from "../components/Trash.svelte";
  import { details } from "../format";
  import { layout } from "../layout.svelte";
  import { closeEdit, view } from "../state.svelte";

  let scope = $state<"date" | "all">();
  /** On a phone one form at a time. */
  let adds = $state<"task" | "event">("task");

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
    {#if !layout.phone}<h2>{kind === "task" ? i18n.t.form.editTask : i18n.t.form.editEvent}</h2>{/if}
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
  {#if layout.phone}
    <section>
      <div class="kind" role="group" aria-label={i18n.t.phone.kind}>
        <button type="button" aria-pressed={adds === "task"} onclick={() => (adds = "task")}>{i18n.t.lists.tasks}</button>
        <button type="button" aria-pressed={adds === "event"} onclick={() => (adds = "event")}>{i18n.t.lists.events}</button>
      </div>
      <div hidden={adds !== "task"}><ItemForm adds="task" /></div>
      <div hidden={adds !== "event"}><ItemForm adds="event" /></div>
    </section>
  {:else}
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
  {/if}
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
  .kind {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-1);
    /* As large as the space above the buttons of the form. */
    margin-bottom: var(--space-4);
    padding: var(--space-1);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
  }
  .kind button {
    min-height: 2.5rem;
    border-color: transparent;
    background: none;
  }
  .kind button[aria-pressed="true"] {
    background: var(--color-accent);
    color: var(--color-on-accent);
    font-weight: 600;
  }
  .choice {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
