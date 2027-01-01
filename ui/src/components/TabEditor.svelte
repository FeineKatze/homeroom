<!-- Arranging the tabs: dragged between three lists, or moved with the arrow
     keys. Pointer events, not the browser's drag and drop, which a touch screen
     does not have and the desktop window takes for files. -->
<script lang="ts" module>
  /** Moving the Settings tab builds Settings anew: show the editor there again. */
  let reveal = false;
</script>

<script lang="ts">
  import { onMount, tick } from "svelte";

  import { i18n } from "../i18n/index.svelte";
  import { layout } from "../layout.svelte";
  import { app, isShown, showTab } from "../state.svelte";
  import { arrangement, moveTab, resetTabs, SLOTS, type Slot, type TabId } from "../tabs.svelte";

  const t = $derived(i18n.t.tabEditor);
  const current = $derived(arrangement(layout.phone));
  const titles = $derived<Record<Slot, string>>({
    hidden: t.hidden,
    first: layout.phone ? t.bottom : t.main,
    second: layout.phone ? t.top : t.side,
  });
  const name = (id: TabId) => (id === "lists" && layout.phone ? i18n.t.phone.tasks : i18n.t.tabs[id].title);

  let root = $state<HTMLElement>();
  let problem = $state("");
  /** The tab being dragged, where the pointer is, and where it would land. */
  let dragged = $state<{ id: TabId; x: number; y: number; to?: { slot: Slot; index: number } }>();

  onMount(() => {
    if (reveal) root?.scrollIntoView?.({ block: "center" });
    reveal = false;
  });

  function put(id: TabId, slot: Slot, index: number) {
    const open = isShown(id);
    reveal = id === "settings";
    const why = moveTab(layout.phone, id, slot, index);
    problem = why ? (why === "fixed" ? t.fixed(name(id)) : why === "empty" ? t.empty(titles.first) : t.full) : "";
    // What was open stays open, wherever it went.
    if (!why && open && slot !== "hidden") showTab(id);
    return !why;
  }

  /** The place under the pointer: before the first tab whose middle is below it. */
  function target(id: TabId, x: number, y: number) {
    const list = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-slot]");
    if (!list || !root?.contains(list)) return;
    const others = [...list.querySelectorAll<HTMLElement>("[data-tab]")].filter((el) => el.dataset.tab !== id);
    const index = others.filter((el) => {
      const box = el.getBoundingClientRect();
      return box.top + box.height / 2 < y;
    }).length;
    return { slot: list.dataset.slot as Slot, index };
  }

  function press(event: PointerEvent, id: TabId) {
    if (event.button > 0 || !event.isPrimary) return;
    // On a touch screen only the handle drags: the rest scrolls the page.
    if (layout.phone && !(event.target as Element).closest(".handle")) return;
    event.preventDefault();
    const from = { x: event.clientX, y: event.clientY };
    const move = (e: PointerEvent) => {
      if (!dragged && Math.hypot(e.clientX - from.x, e.clientY - from.y) < 6) return;
      dragged = { id, x: e.clientX, y: e.clientY, to: target(id, e.clientX, e.clientY) };
    };
    const end = (e: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      const to = dragged?.to;
      dragged = undefined;
      if (e.type === "pointerup" && to) put(id, to.slot, to.index);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  }

  async function onkeydown(event: KeyboardEvent, id: TabId, slot: Slot, index: number) {
    const across = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    const along = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (!across && !along) return;
    event.preventDefault();
    const to = across ? SLOTS[SLOTS.indexOf(slot) + across] : slot;
    if (!to) return;
    const at = across ? current[to].length : Math.max(0, Math.min(current[to].length - 1, index + along!));
    if (put(id, to, at)) {
      await tick();
      root?.querySelector<HTMLElement>(`[data-tab="${id}"] button`)?.focus();
    }
  }

  /** The line that shows where the dragged tab would land: above this one. */
  function marked(slot: Slot, id: TabId) {
    if (dragged?.to?.slot !== slot || id === dragged.id) return false;
    return current[slot].filter((other) => other !== dragged!.id)[dragged.to.index] === id;
  }
  const atEnd = (slot: Slot) =>
    dragged?.to?.slot === slot && dragged.to.index === current[slot].filter((id) => id !== dragged!.id).length;
</script>

<div class="editor" class:phone={layout.phone} bind:this={root}>
  <p class="muted">{t.hint}</p>
  <div class="columns">
    {#each SLOTS as slot (slot)}
      <div class="column" class:over={dragged?.to?.slot === slot} data-slot={slot}>
        <h3 id="tabs-{slot}">{titles[slot]}</h3>
        <ul aria-labelledby="tabs-{slot}" class:end={atEnd(slot)}>
          {#each current[slot] as id, index (id)}
            <li data-tab={id} class:dragged={dragged?.id === id} class:mark={marked(slot, id)} onpointerdown={(e) => press(e, id)}>
              <button class="handle" aria-label={t.move(name(id))} onkeydown={(e) => onkeydown(e, id, slot, index)}>⠿</button>
              <span>
                {name(id)}
                {#if id === "webuntis" && !app.untis}<small class="muted">{app.untisOn ? t.needsLogin : t.extra}</small>{/if}
              </span>
            </li>
          {/each}
        </ul>
      </div>
    {/each}
  </div>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <button onclick={() => ((problem = ""), resetTabs(layout.phone))}>{t.reset}</button>
  {#if dragged}
    <div class="ghost" style:left="{dragged.x}px" style:top="{dragged.y}px" aria-hidden="true">{name(dragged.id)}</div>
  {/if}
</div>

<style>
  .editor {
    max-width: 32rem;
    margin-bottom: var(--space-3);
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }
  .phone .columns {
    grid-template-columns: minmax(0, 1fr);
  }
  .column {
    display: flex;
    flex-direction: column;
    padding: var(--space-2);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
  }
  .column.over {
    border-color: var(--color-accent);
  }
  h3 {
    margin: 0 0 var(--space-2);
    font-size: 0.85rem;
    color: var(--color-muted);
  }
  ul {
    flex: 1;
    min-height: 2.75rem;
    margin: 0;
    padding: 0;
    list-style: none;
    border-bottom: 2px solid transparent;
  }
  ul.end {
    border-bottom-color: var(--color-accent);
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: 2px;
    border-top: 2px solid transparent;
    background: var(--color-surface);
    border-radius: var(--radius-1);
    user-select: none;
    cursor: grab;
  }
  li.mark {
    border-top-color: var(--color-accent);
  }
  li.dragged {
    opacity: 0.45;
  }
  li span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
  }
  .handle {
    flex: none;
    border-color: transparent;
    background: none;
    cursor: grab;
    touch-action: none;
  }
  .ghost {
    position: fixed;
    z-index: 10;
    transform: translate(-1rem, -50%);
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--color-accent);
    border-radius: var(--radius-1);
    background: var(--color-surface);
    pointer-events: none;
  }
</style>
