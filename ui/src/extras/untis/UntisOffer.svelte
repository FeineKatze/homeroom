<!-- Another device offers its WebUntis login: nothing is taken over unasked. -->
<script lang="ts">
  import { i18n } from "../../i18n/index.svelte";
  import { act, app } from "../../state.svelte";

  let busy = $state(false);

  async function answer(id: number, accept: boolean) {
    busy = accept;
    await act((c) => c.answerUntisOffer(id, accept));
    busy = false;
  }
</script>

{#if busy}
  <div class="offer" role="status">{i18n.t.untis.loggingIn}</div>
{:else if app.untisOffer}
  {@const offer = app.untisOffer}
  <div class="offer" role="alertdialog" aria-label={i18n.t.untis.offerTitle}>
    <p>{i18n.t.untis.offer(offer.user, offer.server, offer.from)}</p>
    {#if offer.replaces}<p class="muted">{i18n.t.untis.offerReplaces}</p>{/if}
    <div class="buttons">
      <button onclick={() => answer(offer.id, true)}>{i18n.t.untis.accept}</button>
      <button onclick={() => answer(offer.id, false)}>{i18n.t.untis.decline}</button>
    </div>
  </div>
{/if}

<style>
  .offer {
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--color-accent);
    background: var(--color-surface);
  }
  p {
    margin: 0 0 var(--space-2);
  }
  .buttons {
    display: flex;
    gap: var(--space-2);
  }
</style>
