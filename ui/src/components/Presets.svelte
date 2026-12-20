<!-- The color presets: rename, recolor, remove, add. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { act, app, attempt } from "../state.svelte";

  let name = $state("");
  let problem = $state("");
  let color = $state<string>();
  /** Clicked once, and waiting for the second. */
  let armed = $state<string>();

  let fetching = $state(false);
  let outcome = $state("");

  async function addSubjects() {
    fetching = true;
    outcome = problem = "";
    let added = 0;
    problem = (await attempt(async (c) => (added = await c.addUntisPresets()))) ?? "";
    fetching = false;
    if (!problem) outcome = i18n.t.presets.added(added);
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const as = [name.trim() || null, color!] as const;
    problem = (await attempt((c) => c.addPreset(...as))) ?? "";
    if (!problem) name = "";
  }

  function remove(id: string) {
    if (armed !== id) armed = id;
    else void act((c) => c.deletePreset(id));
  }
</script>

<details>
  <summary>{i18n.t.presets.heading(app.presets.length)}</summary>
  <ul>
    {#each app.presets as p (p.id)}
      <li>
        <input
          type="color"
          value={p.color}
          aria-label={i18n.t.presets.colorOf(p.name ?? p.color)}
          onchange={(e) => {
            const [id, to] = [p.id, e.currentTarget.value];
            void act((c) => c.updatePreset(id, null, to));
          }}
        />
        <input
          value={p.name ?? ""}
          placeholder={i18n.t.common.nameOptional}
          aria-label={i18n.t.presets.nameOf(p.name ?? p.color)}
          onchange={(e) => {
            const [id, to] = [p.id, e.currentTarget.value];
            void act((c) => c.updatePreset(id, to, null));
          }}
        />
        <button
          class="remove"
          title={i18n.t.presets.keepsColor}
          onclick={() => remove(p.id)}
          onblur={() => (armed = undefined)}>{armed === p.id ? i18n.t.presets.confirmRemove : "✕"}</button
        >
      </li>
    {/each}
  </ul>
  <form onsubmit={add}>
    <input type="color" bind:value={color} aria-label={i18n.t.presets.newColor} />
    <input bind:value={name} placeholder={i18n.t.common.nameOptional} aria-label={i18n.t.presets.newName} />
    <button>{i18n.t.presets.add}</button>
  </form>
  {#if app.untis}
    <button class="subjects" disabled={fetching} onclick={addSubjects}>
      {fetching ? i18n.t.presets.fetching : i18n.t.presets.addSubjects}
    </button>
    {#if outcome}<p role="status">{outcome}</p>{/if}
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</details>

<style>
  .subjects {
    margin-top: var(--space-2);
  }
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
