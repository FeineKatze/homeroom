<!-- The two ways to pair: show a code here, or enter the other device's. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { onMount } from "svelte";

  import { api, toAppError, type PairingOffer } from "../api";
  import { layout } from "../layout.svelte";
  import { canScan } from "../platform/scan";
  import { act } from "../state.svelte";
  import Scanner from "./Scanner.svelte";

  let mode = $state<"none" | "show" | "enter">("none");
  let offer = $state<PairingOffer>();
  let code = $state("");
  let joining = $state(false);
  let scanning = $state(false);
  /** What became of the last attempt, if there is something to say. */
  let message = $state("");

  onMount(() => {
    const stop = api.events.onPairingEnded((e) => {
      if (mode !== "show") return;
      mode = "none";
      offer = undefined;
      message = {
        used: i18n.t.pairing.paired,
        expired: i18n.t.pairing.expired,
        cancelled: "",
        too_many_attempts: i18n.t.pairing.tooManyAttempts,
      }[e.reason];
    });
    return () => void stop.then((s) => s());
  });

  async function show() {
    message = "";
    try {
      offer = await api.commands.startPairing();
      mode = "show";
    } catch (e) {
      message = toAppError(e).message;
    }
  }

  function enter() {
    // A code still on show is withdrawn.
    if (mode === "show") void act((c) => c.cancelPairing());
    offer = undefined;
    message = "";
    mode = "enter";
  }

  function close() {
    if (mode === "show") void act((c) => c.cancelPairing());
    if (joining) void act((c) => c.cancelPair());
    mode = "none";
    offer = undefined;
    code = "";
    message = "";
  }

  /** Open the camera, to pair as soon as a code is read. */
  function scan() {
    if (mode === "show") void act((c) => c.cancelPairing());
    offer = undefined;
    code = "";
    message = "";
    mode = "none";
    scanning = true;
  }

  function scanned(read: string) {
    scanning = false;
    void pairWith(read);
  }

  async function join(event: SubmitEvent) {
    event.preventDefault();
    await pairWith(code);
  }

  async function pairWith(text: string) {
    joining = true;
    message = "";
    try {
      const name = await api.commands.pair(text);
      code = "";
      mode = "none";
      message = i18n.t.pairing.pairedWith(name);
    } catch (e) {
      const error = toAppError(e);
      // Cancelling is what the user asked for, not a failure.
      if (error.code !== "pairing_cancelled") {
        const unreachable = error.code === "peer_unreachable" || error.code === "pairing_timeout";
        const advice = unreachable ? ` ${i18n.t.pairing.sameNetwork}` : "";
        message = `${error.message}.${advice}`;
      }
    }
    joining = false;
  }
</script>

{#if scanning}
  <Scanner onfound={scanned} onclose={() => (scanning = false)} />
{/if}

{#if layout.phone && canScan()}
  <button class="scan" onclick={scan}>{i18n.t.scan.button}</button>
{/if}
<div class="buttons">
  <button onclick={show}>{i18n.t.pairing.show}</button>
  <button onclick={enter}>{i18n.t.pairing.enter}</button>
</div>

{#if mode === "show" && offer}
  <div class="box">
    <p>{i18n.t.pairing.explain}</p>
    {#if offer.qr_svg}
      <img alt={i18n.t.pairing.qr} src="data:image/svg+xml,{encodeURIComponent(offer.qr_svg)}" />
    {/if}
    <textarea readonly rows="4" aria-label={i18n.t.pairing.code} value={offer.code}></textarea>
    <div class="buttons">
      <button onclick={() => void navigator.clipboard.writeText(offer!.code)}>{i18n.t.pairing.copy}</button>
      <button onclick={close}>{i18n.t.common.cancel}</button>
    </div>
  </div>
{:else if mode === "enter"}
  <form class="box" onsubmit={join}>
    <textarea bind:value={code} rows="4" placeholder={i18n.t.pairing.paste} aria-label={i18n.t.pairing.code} required
    ></textarea>
    <div class="buttons">
      <button disabled={joining}>{joining ? i18n.t.pairing.pairing : i18n.t.pairing.pair}</button>
      <button type="button" onclick={close}>{i18n.t.common.cancel}</button>
    </div>
  </form>
{/if}
{#if joining && mode === "none"}
  <div class="buttons">
    <p role="status">{i18n.t.pairing.pairing}</p>
    <button onclick={close}>{i18n.t.common.cancel}</button>
  </div>
{/if}
{#if message}
  <p role="status">{message}</p>
{/if}

<style>
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .scan {
    width: 100%;
    margin-bottom: var(--space-2);
  }
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-1);
  }
  img {
    align-self: center;
  }
  textarea {
    width: 100%;
    font-family: var(--font-mono);
    word-break: break-all;
  }
</style>
