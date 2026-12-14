<!-- A paired device, or one that has been revoked. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { PeerStatus } from "../api";
  import { ago } from "../format";
  import { act, attempt } from "../state.svelte";

  let { peer, now }: { peer: PeerStatus; now: number } = $props();

  let address = $state("");
  let problem = $state("");
  /** Unpairing and revoking take a second click. */
  let armed = $state<"unpair" | "revoke">();

  const progress = $derived(
    peer.newer_format ? ` · ${i18n.t.peer.updateApp}` : peer.synced ? "" : ` · ${i18n.t.peer.syncing}`,
  );

  async function addAddress(event: SubmitEvent) {
    event.preventDefault();
    const typed = address.trim();
    if (!typed) return;
    problem = (await attempt((c) => c.addAddress(peer.id, typed))) ?? "";
    if (!problem) address = "";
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
    <div class="muted">{i18n.t.peer.revoked}</div>
  {:else}
    <div>
      {peer.online
        ? i18n.t.peer.online(i18n.t.peer.paths[peer.path!], peer.addr!) + progress
        : i18n.t.peer.offline}
    </div>
    <div class="muted">{peer.last_sync ? i18n.t.peer.lastSync(ago(peer.last_sync, now)) : i18n.t.peer.neverSynced}</div>
    <details>
      <summary class="muted">{i18n.t.peer.manage}</summary>
      <ul class="muted">
        {#each peer.addresses as a (a.addr)}
          <li>{a.tailnet ? i18n.t.peer.tailnet : i18n.t.peer.local}: {a.addr}</li>
        {/each}
        {#each peer.manual_addresses as manual (manual)}
          <li>
            {i18n.t.peer.manual}: {manual}
            <button class="link" onclick={() => act((c) => c.removeAddress(peer.id, manual))}>{i18n.t.common.remove}</button
            >
          </li>
        {/each}
      </ul>
      <form onsubmit={addAddress}>
        <input bind:value={address} placeholder={i18n.t.peer.addressHint} aria-label={i18n.t.peer.addressFor(peer.name)} />
        <button>{i18n.t.peer.addAddress}</button>
      </form>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <div class="actions">
        <button title={i18n.t.peer.unpairHint} onclick={unpair} onblur={() => (armed = undefined)}>
          {armed === "unpair" ? i18n.t.peer.confirmUnpair : i18n.t.peer.unpair}
        </button>
        <button
          class="danger"
          title={i18n.t.peer.revokeHint}
          onclick={revoke}
          onblur={() => (armed = undefined)}
        >
          {armed === "revoke" ? i18n.t.peer.confirmRevoke : i18n.t.peer.revoke}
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
