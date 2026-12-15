<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { onMount } from "svelte";

  import Pairing from "../components/Pairing.svelte";
  import PeerRow from "../components/PeerRow.svelte";
  import { layout } from "../layout.svelte";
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

<div class="devices" class:phone={layout.phone}>
<div class="this">
  {#if draft === undefined}
    <span><strong>{snapshot.name}</strong> <span class="muted">{i18n.t.devices.thisDevice}</span></span>
    <button onclick={() => (draft = snapshot.name)}>{i18n.t.devices.rename}</button>
  {:else}
    <form onsubmit={rename}>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={draft} aria-label={i18n.t.devices.name} autofocus />
      <button>{i18n.t.common.save}</button>
      <button type="button" onclick={() => (draft = undefined)}>{i18n.t.common.cancel}</button>
    </form>
  {/if}
</div>
<p class="muted id">{snapshot.device_id} · {i18n.t.devices.port(snapshot.port)}</p>

<Pairing />

<h2>{i18n.t.devices.paired}</h2>
{#if snapshot.peers.length}
  <ul class="peers">
    {#each snapshot.peers as peer (peer.id)}
      <PeerRow {peer} {now} />
    {/each}
  </ul>
{:else}
  <p class="muted">{i18n.t.devices.nonePaired}</p>
{/if}
</div>

<style>
  .this,
  form {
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
    padding-bottom: var(--space-3);
    border-bottom: 2px solid var(--color-border);
  }
  h2 {
    margin-top: var(--space-4);
  }

  /* On a phone: controls and text as big as in the rest of the app. */
  .phone :global(button),
  .phone :global(input),
  .phone :global(textarea) {
    min-height: 2.75rem;
  }
  .phone :global(textarea) {
    min-height: 6rem;
  }
  /* The two ways to pair, and what is done to a device, share a row. */
  .phone :global(.buttons button),
  .phone :global(.actions button) {
    flex: 1;
  }
  .phone :global(summary) {
    display: flex;
    align-items: center;
    min-height: 2.75rem;
  }
  .phone .id {
    font-size: inherit;
  }
  .phone :global(.link) {
    min-height: 2.75rem;
    padding-inline: var(--space-2);
  }
</style>
