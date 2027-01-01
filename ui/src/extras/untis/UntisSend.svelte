<!-- Giving this device's WebUntis login to another paired one. -->
<script lang="ts">
  import { i18n } from "../../i18n/index.svelte";
  import { app, attempt } from "../../state.svelte";

  const peers = $derived(app.snapshot?.peers.filter((p) => p.online && !p.revoked) ?? []);
  /** The name of the device being waited for. */
  let waiting = $state("");
  let done = $state("");
  let problem = $state("");

  async function send(id: string, name: string) {
    waiting = name;
    done = problem = "";
    const reason = await attempt((c) => c.sendUntis(id));
    waiting = "";
    if (reason) problem = reason;
    else done = i18n.t.untis.sent(name);
  }
</script>

<div class="send">
  <p class="muted">{i18n.t.untis.sendHint}</p>
  {#each peers as peer (peer.id)}
    <button disabled={!!waiting} onclick={() => send(peer.id, peer.name)}>{i18n.t.untis.sendTo(peer.name)}</button>
  {:else}
    <p class="muted">{i18n.t.untis.nobody}</p>
  {/each}
  {#if waiting}<p role="status">{i18n.t.untis.waiting(waiting)}</p>{/if}
  {#if done}<p role="status">{done}</p>{/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</div>

<style>
  .send {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }
  p {
    margin: 0;
  }
</style>
