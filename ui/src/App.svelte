<!-- Placeholder. It shows that the backend answers, and nothing more. -->
<script lang="ts">
  import { onMount } from "svelte";

  import { api, backendKind, toAppError, type Snapshot } from "./api";

  let snapshot = $state<Snapshot>();
  let error = $state("");
  /** The data could not be opened at all. */
  let startupFailed = $state(false);

  async function load() {
    try {
      const status = await api.commands.startupStatus();
      startupFailed = !status.ready;
      if (status.error) {
        error = `${status.error.code}: ${status.error.message}`;
        return;
      }
      const today = new Date().toLocaleDateString("sv"); // YYYY-MM-DD, local
      snapshot = await api.commands.snapshot(today);
      error = "";
    } catch (e) {
      error = toAppError(e).message;
    }
  }

  async function retry() {
    await api.commands.retryStartup();
    await load();
  }

  onMount(() => {
    const unlisten = api.events.onCoreEvent(() => void load());
    void unlisten.then(load);
    return () => void unlisten.then((stop) => stop());
  });
</script>

<main>
  <h1>Homeroom</h1>
  {#if error}
    <p role="alert">{error}</p>
    {#if startupFailed}
      <button onclick={retry}>Try again</button>
    {/if}
  {:else if snapshot}
    <p>
      Placeholder. {backendKind} backend: {snapshot.name}, {snapshot.tasks.length} tasks,
      {snapshot.events.length} events, {snapshot.peers.length} peers.
    </p>
  {:else}
    <p>Loading…</p>
  {/if}
</main>
