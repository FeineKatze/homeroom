<!-- A preset, a color of one's own, or none. -->
<script lang="ts">
  import { onBack } from "../platform/back";
  import { i18n } from "../i18n/index.svelte";
  import { layout } from "../layout.svelte";
  import { app, attempt } from "../state.svelte";

  let {
    color,
    preset,
    onpick,
    align = "right",
  }: {
    color: string;
    preset: string | null;
    /** The side of the button the choices line up with. */
    align?: "left" | "right";
    /** As the commands take them: a preset id, or a color, `""` for none. */
    onpick: (color: string | null, preset: string | null) => void;
  } = $props();

  let open = $state(false);
  // On a phone the picker is a sheet, and the back button closes it first.
  $effect(() => {
    if (open && layout.phone) return onBack(() => (open = false));
  });
  let name = $state("");
  let problem = $state("");
  let root = $state<HTMLElement>();

  /** Pressing or tabbing to anything else puts the choices away. */
  function elsewhere(event: Event) {
    if (open && !root?.contains(event.target as Node)) open = false;
  }

  const current = $derived(app.presets.find((p) => p.id === preset));

  function pick(color: string | null, preset: string | null) {
    open = false;
    onpick(color, preset);
  }

  async function keep(event: SubmitEvent) {
    event.preventDefault();
    const [as, shown] = [name.trim() || null, color];
    let id: string | undefined;
    problem = (await attempt(async (c) => (id = await c.addPreset(as, shown)))) ?? "";
    if (problem) return;
    name = "";
    open = false;
    if (id) onpick(null, id);
  }
</script>

<svelte:document
  onpointerdown={elsewhere}
  onfocusin={elsewhere}
  onkeydown={(e) => e.key === "Escape" && (open = false)}
/>

<div class="picker" bind:this={root}>
  <button type="button" aria-expanded={open} title={i18n.t.color.color} onclick={() => (open = !open)}>
    <span class="swatch" style:background={color}></span>
    {current?.name ?? i18n.t.color.color}
  </button>
  {#if open}
    <div class="choices" class:left={align === "left"} class:sheet={layout.phone}>
      <div class="swatches">
        <button type="button" title={i18n.t.color.none} aria-label={i18n.t.color.none} onclick={() => pick("", null)}>
          <span class="swatch none"></span>
        </button>
        {#each app.presets as p (p.id)}
          <button
            type="button"
            title={p.name ?? p.color}
            aria-label={p.name ?? p.color}
            aria-pressed={p.id === preset}
            onclick={() => pick(null, p.id)}
          >
            <span class="swatch" style:background={p.color}></span>
          </button>
        {/each}
      </div>
      <label>
        {i18n.t.color.custom}
        <input type="color" value={color} onchange={(e) => pick(e.currentTarget.value, null)} />
      </label>
      {#if !preset}
        <form onsubmit={keep}>
          <input bind:value={name} placeholder={i18n.t.common.nameOptional} aria-label={i18n.t.color.presetName} />
          <button>{i18n.t.color.saveAsPreset}</button>
        </form>
        {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
  }
  .picker > button {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .choices {
    position: absolute;
    z-index: 5;
    top: calc(100% + var(--space-1));
    right: 0;
    width: 15rem;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
    background: var(--color-bg);
  }
  .choices.left {
    right: auto;
    left: 0;
  }
  .choices.sheet {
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
  .swatches,
  label,
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .swatches button {
    padding: var(--space-1);
  }
  .sheet .swatches button {
    padding: var(--space-2);
  }
  .swatches button[aria-pressed="true"] {
    border-color: var(--color-text);
  }
  .swatch {
    display: block;
    width: 1.1em;
    height: 1.1em;
    border-radius: var(--radius-round);
  }
  .none {
    background: var(--color-no-color);
  }
  /* The name on a line of its own, so that its hint is not cut off. */
  form input {
    width: 100%;
  }
</style>
