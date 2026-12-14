<!-- One task or event in a list. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { Item } from "../api";
  import { deleting } from "../deleting.svelte";
  import { details } from "../format";
  import { act, closeEdit, edit, view } from "../state.svelte";

  let { item, kind }: { item: Item; kind: "task" | "event" } = $props();

  /** The button clicked once, and waiting for the second click. */
  let armed = $state<"delete" | "skip">();

  const line = $derived(details(item));
  const open = $derived(view.editing?.item.id === item.id && view.editing.item.date === item.date);

  function tick(done: boolean) {
    const { id, date } = item;
    void act((c) => (date ? c.setOccurrenceDone(id, date, done) : c.setTaskDone(id, done)));
  }

  function remove() {
    if (deleting.twice && armed !== "delete") {
      armed = "delete";
      return;
    }
    const { id } = item;
    if (view.editing?.item.id === id) closeEdit();
    void act((c) => (kind === "task" ? c.deleteTask(id) : c.deleteEvent(id)));
  }

  function skip() {
    if (deleting.twice && armed !== "skip") {
      armed = "skip";
      return;
    }
    const { id, date } = item;
    if (date) void act((c) => c.skipOccurrence(id, date));
  }
</script>

<li class:done={item.done} class:open style:--bar={item.color}>
  {#if kind === "task"}
    <input
      type="checkbox"
      checked={item.done}
      aria-label={i18n.t.item.done(item.title)}
      onchange={(e) => tick(e.currentTarget.checked)}
    />
  {/if}
  <button class="text" title={i18n.t.item.edit} aria-current={open} onclick={() => edit(kind, item)}>
    <span class="title">{item.title}</span>
    {#if line}<span class="muted small">{line}</span>{/if}
    {#if item.description}
      <span class="muted small description" title={item.description}>{item.description}</span>
    {/if}
  </button>
  {#if item.date}
    <button class="link" title={i18n.t.item.skipHint} onclick={skip} onblur={() => (armed = undefined)}
      >{armed === "skip" ? i18n.t.item.sure : i18n.t.item.skip}</button
    >
  {/if}
  <button
    class="delete"
    aria-label={i18n.t.item.deleteLabel(item.title)}
    title={item.date ? i18n.t.item.deleteSeries : i18n.t.item.deleteHint}
    onclick={remove}
    onblur={() => (armed = undefined)}
    >{armed === "delete" ? (item.date ? i18n.t.item.deleteAll : i18n.t.item.sure) : "✕"}</button
  >
</li>

<style>
  li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) 0 var(--space-2) calc(var(--space-2) + 4px);
    border-bottom: 1px solid var(--color-border);
  }
  input {
    flex: none;
    /* Odd, like the height of the text beside it: centering then lands on a
       whole pixel, and every box is drawn the same size. */
    width: 19px;
    height: 19px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow-wrap: anywhere;
    /* A button that reads as the row's text. */
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
  }
  button.text:hover {
    background: none;
    color: var(--color-accent);
  }
  .open {
    background: var(--color-surface);
  }
  .small {
    font-size: 0.9em;
    /* Whole pixels, or rows drift to fractions of one. */
    line-height: 18px;
  }
  .description {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    white-space: pre-line;
  }
  .done .title {
    text-decoration: line-through;
    opacity: 0.6;
  }
  button:not(.text) {
    flex: none;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    text-decoration: underline;
  }
  .link:hover {
    background: none;
    color: var(--color-accent);
  }
  .delete:hover {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
</style>
