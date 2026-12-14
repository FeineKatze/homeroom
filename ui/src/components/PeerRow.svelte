<!-- A paired device, or one that has been revoked. -->
<script lang="ts">
  import type { ConnPath, PeerStatus } from "../api";
  import { ago } from "../format";
  import { act } from "../state.svelte";

  let { peer, now }: { peer: PeerStatus; now: number } = $props();

  const PATHS: Record<ConnPath, string> = { lan: "LAN", tailnet: "Tailnet", manual: "Manual" };

  let address = $state("");
  /** Unpairing and revoking take a second click. */
  let armed = $state<"unpair" | "revoke">();

  const progress = $derived(
    peer.newer_format ? " · not syncing: update this app" : peer.synced ? "" : " · syncing…",
  );

  async function addAddress(event: SubmitEvent) {
    event.preventDefault();
    const typed = address.trim();
    if (!typed) return;
    address = "";
    await act((c) => c.addAddress(peer.id, typed));
  }

  function unpair() {
    if (armed !== "unpair") armed = "unpair";
    else void act((c) => c.removePeer(peer.id));
  }

  function revoke() {
    if (armed !== "revoke") armed = "revoke";
    else void act((c) => c.revokePeer(peer.id));
  }
</script>

<li>
  <div class="name">
    <span class="dot" class:online={peer.online}></span>
    <strong>{peer.name}</strong>
  </div>
  {#if peer.revoked}
    <div class="muted">revoked</div>
  {:else}
    <div>
      {peer.online ? `online via ${PATHS[peer.path!]} (${peer.addr})${progress}` : "offline"}
    </div>
    <div class="muted">{peer.last_sync ? `last sync ${ago(peer.last_sync, now)}` : "never synced"}</div>
    <details>
      <summary class="muted">Manage</summary>
      <ul class="muted">
        {#each peer.addresses as a (a.addr)}
          <li>{a.tailnet ? "tailnet" : "local"}: {a.addr}</li>
        {/each}
        {#each peer.manual_addresses as manual (manual)}
          <li>
            manual: {manual}
            <button class="link" onclick={() => act((c) => c.removeAddress(peer.id, manual))}>remove</button>
          </li>
        {/each}
      </ul>
      <form onsubmit={addAddress}>
        <input bind:value={address} placeholder="IP or host[:port]" aria-label="Add address for {peer.name}" />
        <button>Add address</button>
      </form>
      <div class="actions">
        <button title="This device only forgets it" onclick={unpair} onblur={() => (armed = undefined)}>
          {armed === "unpair" ? "Click again to unpair (this device only)" : "Unpair"}
        </button>
        <button
          class="danger"
          title="Shut it out of every device"
          onclick={revoke}
          onblur={() => (armed = undefined)}
        >
          {armed === "revoke" ? "Click again: permanent, on all devices" : "Revoke"}
        </button>
      </div>
    </details>
  {/if}
</li>

<style>
  li {
    overflow-wrap: anywhere;
  }
  :global(ul.peers) > li {
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--color-border);
  }
  :global(ul.peers) > li:last-child {
    border-bottom: 0;
  }
  .name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .dot {
    width: 0.7em;
    height: 0.7em;
    border-radius: var(--radius-round);
    background: var(--color-muted);
  }
  .dot.online {
    background: var(--color-success);
  }
  summary {
    cursor: pointer;
  }
  form,
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
  input {
    flex: 1;
    min-width: 8em;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    text-decoration: underline;
  }
  .link:hover {
    background: none;
    color: var(--color-accent);
  }
  .danger:hover {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
</style>
