<script lang="ts">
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
<p class="muted">The debug log comes in step 6.</p>

<style>
  label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }
</style>
