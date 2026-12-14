<!-- A preset, a color of one's own, or none. -->
<script lang="ts">
  import { act, app } from "../state.svelte";

  let {
    color,
    preset,
    onpick,
  }: {
    color: string;
    preset: string | null;
    /** As the commands take them: a preset id, or a color, `""` for none. */
    onpick: (color: string | null, preset: string | null) => void;
  } = $props();

  let open = $state(false);
  let name = $state("");

  const current = $derived(app.presets.find((p) => p.id === preset));

  function pick(color: string | null, preset: string | null) {
    open = false;
    onpick(color, preset);
  }

  async function keep(event: SubmitEvent) {
    event.preventDefault();
    const [as, shown] = [name.trim() || null, color];
    name = "";
    open = false;
    let id: string | undefined;
    await act(async (c) => (id = await c.addPreset(as, shown)));
    if (id) onpick(null, id);
  }
</script>

<div class="picker">
  <button type="button" aria-expanded={open} title="Color" onclick={() => (open = !open)}>
    <span class="swatch" style:background={color}></span>
    {current?.name ?? "Color"}
  </button>
  {#if open}
    <div class="choices">
      <div class="swatches">
        <button type="button" title="No color" aria-label="No color" onclick={() => pick("", null)}>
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
        Custom
        <input type="color" value={color} onchange={(e) => pick(e.currentTarget.value, null)} />
      </label>
      {#if !preset}
        <form onsubmit={keep}>
          <input bind:value={name} placeholder="Name (optional)" aria-label="Preset name" />
          <button>Save as preset</button>
        </form>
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
    border: 2px dashed var(--color-muted);
  }
  form input {
    flex: 1;
    min-width: 0;
  }
</style>
