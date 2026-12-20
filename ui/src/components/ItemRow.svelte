<!-- One task or event in a list. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { Item } from "../api";
  import { details } from "../format";
  import { layout } from "../layout.svelte";
  import { act, closeEdit, edit, hideDate, hideItem, markDone, view } from "../state.svelte";

  let { item, kind }: { item: Item; kind: "task" | "event" } = $props();

  const line = $derived(details(item));
  const open = $derived(view.editing?.item.id === item.id && view.editing.item.date === item.date);

  function tick(done: boolean) {
    const { id, date } = item;
    markDone(id, date ?? null, done);
    void act((c) => (date ? c.setOccurrenceDone(id, date, done) : c.setTaskDone(id, done)), "items");
  }

  // Both can be undone from "Recently deleted", so one click is enough.
  function remove() {
    const { id } = item;
    if (view.editing?.item.id === id) closeEdit();
    hideItem(id);
    void act((c) => (kind === "task" ? c.deleteTask(id) : c.deleteEvent(id)), "items");
  }

  function skip() {
    const { id, date } = item;
    if (!date) return;
    hideDate(id, date);
    void act((c) => c.skipOccurrence(id, date), "items");
  }
</script>

<li class:done={item.done} class:open class:phone={layout.phone} style:--bar={item.color}>
  {#if kind === "task"}
    <label class="tick">
      <input
        type="checkbox"
        checked={item.done}
        aria-label={i18n.t.item.done(item.title)}
        onchange={(e) => tick(e.currentTarget.checked)}
      />
    </label>
  {/if}
  <button class="text" title={i18n.t.item.edit} aria-current={open} onclick={() => edit(kind, item)}>
    <span class="title">{item.title}</span>
    {#if line}<span class="muted small">{line}</span>{/if}
    {#if item.description}
      <span class="muted small description" title={item.description}>{item.description}</span>
    {/if}
  </button>
  {#if item.date}
    <button class="link" title={i18n.t.item.skipHint} onclick={skip}>{i18n.t.item.skip}</button>
  {/if}
  <button
    class="delete"
    aria-label={i18n.t.item.deleteLabel(item.title)}
    title={item.date ? i18n.t.item.deleteSeries : i18n.t.item.deleteHint}
    onclick={remove}>✕</button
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
  .tick {
    flex: none;
    display: flex;
  }
  input {
    flex: none;
    /* Browsers give a checkbox uneven margins, which push it off center. */
    margin: 0;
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
  /* Fingers: every control at least 44px, and the text fills the row. */
  .phone {
    gap: var(--space-1);
    padding-block: 0;
    min-height: 3.5rem;
  }
  .phone .tick {
    width: 2.75rem;
    height: 2.75rem;
    margin-left: calc(var(--space-2) * -1);
    align-items: center;
    justify-content: center;
  }
  .phone input {
    width: 1.5rem;
    height: 1.5rem;
  }
  .phone .text {
    align-self: stretch;
    justify-content: center;
    padding-block: var(--space-2);
  }
  .phone button:not(.text) {
    min-width: 2.75rem;
    min-height: 2.75rem;
  }
  .phone .link {
    padding-inline: var(--space-2);
  }
  .delete:hover {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
</style>
