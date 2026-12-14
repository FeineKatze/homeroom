<!-- The color presets: rename, recolor, remove, add. -->
<script lang="ts">
  import { act, app } from "../state.svelte";

  let name = $state("");
  let color = $state<string>();
  /** Removing takes a second click. */
  let armed = $state<string>();

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const as = [name.trim() || null, color!] as const;
    await act((c) => c.addPreset(...as));
    name = "";
  }

  function remove(id: string) {
    if (armed !== id) armed = id;
    else void act((c) => c.deletePreset(id));
  }
</script>

<details>
  <summary>Color presets ({app.presets.length})</summary>
  <ul>
    {#each app.presets as p (p.id)}
      <li>
        <input
          type="color"
          value={p.color}
          aria-label="Color of {p.name ?? p.color}"
          onchange={(e) => {
            const [id, to] = [p.id, e.currentTarget.value];
            void act((c) => c.updatePreset(id, null, to));
          }}
        />
        <input
          value={p.name ?? ""}
          placeholder="Name (optional)"
          aria-label="Name of {p.name ?? p.color}"
          onchange={(e) => {
            const [id, to] = [p.id, e.currentTarget.value];
            void act((c) => c.updatePreset(id, to, null));
          }}
        />
        <button
          class="remove"
          title="What uses it keeps the color"
          onclick={() => remove(p.id)}
          onblur={() => (armed = undefined)}>{armed === p.id ? "Remove?" : "✕"}</button
        >
      </li>
    {/each}
  </ul>
  <form onsubmit={add}>
    <input type="color" bind:value={color} aria-label="Color of the new preset" />
    <input bind:value={name} placeholder="Name (optional)" aria-label="Name of the new preset" />
    <button>Add preset</button>
  </form>
</details>

<style>
  summary {
    cursor: pointer;
  }
  ul {
    margin-block: var(--space-2);
  }
  li,
  form {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }
  input:not([type="color"]) {
    flex: 1;
    min-width: 0;
  }
  .remove:hover {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
</style>
