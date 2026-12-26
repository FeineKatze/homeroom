<!-- What is wrong, across the top, for as long as it is. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { app } from "../state.svelte";

  const warnings = $derived(
    [
      app.snapshot?.this_device_revoked && i18n.t.warnings.revoked,
      app.snapshot?.network_error && i18n.t.warnings.networkOff(app.snapshot.network_error.message),
      app.snapshot?.key_warning,
      app.snapshot?.settings_reset && i18n.t.warnings.settingsReset,
      app.notice?.message,
      app.failed?.message,
    ].filter((w): w is string => !!w),
  );
</script>

{#if warnings.length}
  <ul role="alert">
    {#each warnings as warning (warning)}
      <li>{warning}</li>
    {/each}
  </ul>
{/if}

<style>
  li {
    padding: var(--space-2) var(--space-4);
    background: var(--color-danger-bg);
    border-bottom: 1px solid var(--color-danger);
  }
</style>
