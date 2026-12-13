<!-- What is wrong, across the top, for as long as it is. -->
<script lang="ts">
  import { app } from "../state.svelte";

  const warnings = $derived(
    [
      app.snapshot?.this_device_revoked &&
        "This device has been revoked by another device. It no longer syncs.",
      app.snapshot?.network_error && `Networking is off: ${app.snapshot.network_error.message}`,
      app.snapshot?.key_warning,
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
