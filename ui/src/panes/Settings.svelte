<script lang="ts">
  import type { DiscoveryMode } from "../api";
  import { act, app } from "../state.svelte";
  import { chooseTheme, THEMES, themeChoice, type ThemeChoice } from "../theme";

  let choice = $state(themeChoice());
</script>

<label>
  Theme
  <select bind:value={choice} onchange={() => chooseTheme(choice as ThemeChoice)}>
    <option value="system">Follow system</option>
    {#each THEMES as theme (theme.id)}
      <option value={theme.id}>{theme.name}</option>
    {/each}
  </select>
</label>
<details>
  <summary>Advanced</summary>
  <label>
    Discovery
    <select
      value={app.snapshot?.discovery}
      onchange={(e) => {
        const mode = e.currentTarget.value as DiscoveryMode;
        void act((c) => c.setDiscovery(mode));
      }}
    >
      <option value="lan">LAN only</option>
      <option value="auto">Auto</option>
      <option value="known">Always try known addresses</option>
    </select>
  </label>
  <p class="muted">
    How other devices are found. Auto is right unless your network blocks discovery, or you want to stay on
    the local network only.
  </p>
  <p class="muted">The debug log comes in step 6.</p>
</details>

<style>
  label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }
  summary {
    cursor: pointer;
    margin-bottom: var(--space-3);
  }
  label {
    flex-wrap: wrap;
  }
</style>
