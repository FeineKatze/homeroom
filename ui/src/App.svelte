<!-- Placeholder. It shows that the backend answers, and nothing more. -->
<script lang="ts">
  import { onMount } from "svelte";

  import { api, backendKind, toAppError, type Snapshot } from "./api";

  let snapshot = $state<Snapshot>();
  let error = $state("");

  async function load() {
    try {
      const today = new Date().toLocaleDateString("sv"); // YYYY-MM-DD, local
      snapshot = await api.commands.snapshot(today);
      error = "";
    } catch (e) {
      error = toAppError(e).message;
    }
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
  {:else if snapshot}
    <p>
      Placeholder. {backendKind} backend: {snapshot.name}, {snapshot.tasks.length} tasks,
      {snapshot.events.length} events, {snapshot.peers.length} peers.
    </p>
  {:else}
    <p>Loading…</p>
  {/if}
</main>
