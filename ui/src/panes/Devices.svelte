<script lang="ts">
  import { onMount } from "svelte";

  import type { DiscoveryMode } from "../api";
  import Pairing from "../components/Pairing.svelte";
  import PeerRow from "../components/PeerRow.svelte";
  import { act, app } from "../state.svelte";

  const snapshot = $derived(app.snapshot!);

  /** Keeps "5s ago" moving. */
  let now = $state(Date.now());
  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 5000);
    return () => clearInterval(timer);
  });

  /** The name being typed; `undefined` while not renaming. */
  let draft = $state<string>();

  async function rename(event: SubmitEvent) {
    event.preventDefault();
    const name = draft?.trim();
    draft = undefined;
    if (name) await act((c) => c.setName(name));
  }
</script>

<div class="this">
  {#if draft === undefined}
    <span><strong>{snapshot.name}</strong> <span class="muted">(this device)</span></span>
    <button onclick={() => (draft = snapshot.name)}>Rename</button>
  {:else}
    <form onsubmit={rename}>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={draft} aria-label="Device name" autofocus />
      <button>Save</button>
      <button type="button" onclick={() => (draft = undefined)}>Cancel</button>
    </form>
  {/if}
</div>
<p class="muted id">{snapshot.device_id} · port {snapshot.port}</p>

<Pairing />

<h2>Paired devices</h2>
{#if snapshot.peers.length}
  <ul class="peers">
    {#each snapshot.peers as peer (peer.id)}
      <PeerRow {peer} {now} />
    {/each}
  </ul>
{:else}
  <p class="muted">No paired devices yet.</p>
{/if}

<label>
  Discovery
  <select
    value={snapshot.discovery}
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

<style>
  .this,
  form,
  label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  form {
    flex: 1;
  }
  input {
    flex: 1;
    min-width: 8em;
  }
  .id {
    font-size: 0.9em;
    overflow-wrap: anywhere;
    margin-bottom: var(--space-3);
  }
  h2 {
    margin-top: var(--space-4);
  }
  label {
    justify-content: flex-start;
    margin-top: var(--space-4);
  }
</style>
