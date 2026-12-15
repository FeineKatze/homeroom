<!-- A time typed as HH:MM, with the colon coming by itself, or picked from the
     selector under it. -->
<script lang="ts">
  import { onBack } from "../platform/back";
  import { i18n } from "../i18n/index.svelte";
  import { addColon, parseTime } from "../itemForm";
  import { layout } from "../layout.svelte";
  import { lineUpRight } from "../popover";
  import { pad } from "../timePick";
  import { timeSelector } from "../timeSelector.svelte";
  import TimeClock from "./TimeClock.svelte";
  import TimeColumns from "./TimeColumns.svelte";

  let { value = $bindable(), label, disabled = false }: { value: string; label: string; disabled?: boolean } = $props();

  /** Where a selector starts for an empty field. */
  const START = "08:00";

  let open = $state(false);
  // On a phone the picker is a sheet, and the back button closes it first.
  $effect(() => {
    if (open && layout.phone) return onBack(() => (open = false));
  });
  let alignRight = $state(false);
  /** What the clock shows until OK takes it. */
  let draft = $state("");
  let root = $state<HTMLElement>();
  let popup = $state<HTMLElement>();

  const shown = $derived(timeSelector.kind === "clock" ? draft : value);
  const parts = $derived((parseTime(shown) || START).split(":").map(Number) as [number, number]);

  function typed(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    // Not while deleting, or the colon could never be removed.
    const adding = (event as InputEvent).inputType === "insertText";
    value = adding ? addColon(input.value) : input.value;
    input.value = value;
    draft = value;
  }

  /** "8" becomes "08:00"; what is no time stays, to be complained about. */
  const tidy = () => (value = parseTime(value) ?? value);

  function show() {
    if (open) return;
    draft = value;
    alignRight = lineUpRight(root!, 17);
    open = true;
    queueMicrotask(() => popup?.scrollIntoView?.({ block: "nearest" }));
  }

  function picked(hour: number, minute: number) {
    const time = `${pad(hour)}:${pad(minute)}`;
    if (timeSelector.kind === "clock") draft = time;
    else value = time;
  }

  function take() {
    value = `${pad(parts[0])}:${pad(parts[1])}`;
    open = false;
  }

  function clear() {
    value = "";
    open = false;
  }

  function elsewhere(event: Event) {
    if (open && !root?.contains(event.target as Node)) open = false;
  }
</script>

<svelte:document
  onpointerdown={elsewhere}
  onfocusin={elsewhere}
  onkeydown={(e) => e.key === "Escape" && (open = false)}
/>

<div class="time" bind:this={root}>
  <input
    {value}
    aria-label={label}
    placeholder={i18n.t.form.time}
    inputmode={layout.phone ? "none" : "numeric"}
    {disabled}
    onclick={show}
    oninput={typed}
    onblur={tidy}
    onkeydown={(e) => e.key === "Enter" && (open = false)}
  />
  {#if open}
    <div class="popup" class:right={alignRight} class:sheet={layout.phone} role="group" aria-label={i18n.t.time.selector} bind:this={popup}>
      {#if timeSelector.kind === "clock"}
        <TimeClock hour={parts[0]} minute={parts[1]} onchange={picked} />
        <div class="actions clock">
          <button type="button" onclick={() => (open = false)}>{i18n.t.common.cancel}</button>
          <button type="button" onclick={clear}>{i18n.t.time.none}</button>
          <button type="button" onclick={take}>{i18n.t.time.ok}</button>
        </div>
      {:else}
        <TimeColumns hour={parts[0]} minute={parts[1]} onchange={picked} />
        <div class="actions">
          <button type="button" onclick={clear}>{i18n.t.time.none}</button>
          <span></span>
          <button type="button" onclick={take}>{i18n.t.time.ok}</button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .time {
    position: relative;
  }
  input {
    width: 5.5em;
  }
  .popup {
    position: absolute;
    z-index: 5;
    top: calc(100% + var(--space-1));
    left: 0;
    width: 17rem;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
    background: var(--color-bg);
  }
  .popup.right {
    left: auto;
    right: 0;
  }
  /* On a phone the choices rise from the bottom of the screen. */
  .popup.sheet {
    position: fixed;
    top: auto;
    left: 0;
    right: 0;
    bottom: 0;
    width: auto;
    max-height: 85dvh;
    overflow-y: auto;
    padding-bottom: calc(var(--space-4) + var(--safe-bottom));
    border-width: 1px 0 0;
    border-radius: var(--radius-2) var(--radius-2) 0 0;
  }
  .actions {
    display: flex;
    gap: var(--space-2);
  }
  span {
    flex: 1;
  }
  /* Cancel left, no time in the middle, OK right. */
  .clock {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
</style>
