<!-- The camera, full screen, looking for the pairing code of another device. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { onMount } from "svelte";

  import { onBack } from "../platform/back";
  import { startScan } from "../platform/scan";

  let { onfound, onclose }: { onfound: (code: string) => void; onclose: () => void } = $props();

  let video = $state<HTMLVideoElement>();
  let status = $state(i18n.t.scan.opening);
  /** The camera does not run: only Close is left. */
  let ended = $state(false);

  onMount(() => {
    const stop = startScan(video!, {
      ready: () => (status = i18n.t.scan.point),
      found: (code) => onfound(code),
      problem: (problem) => {
        status = i18n.t.scan[problem];
        if (problem !== "foreign") ended = true;
      },
      hidden: onclose,
    });
    const off = onBack(onclose);
    return () => {
      stop();
      off();
    };
  });
</script>

<div class="scanner" role="dialog" aria-label={i18n.t.scan.title}>
  <!-- playsinline and muted: without them the preview may not play in a web view. -->
  <video bind:this={video} playsinline muted hidden={ended}></video>
  <p role="status">{status}</p>
  <button onclick={onclose}>{ended ? i18n.t.scan.close : i18n.t.common.cancel}</button>
</div>

<style>
  .scanner {
    position: fixed;
    inset: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: calc(var(--safe-top) + var(--space-3)) var(--space-4) calc(var(--safe-bottom) + var(--space-4));
    background: var(--color-bg);
  }
  video {
    flex: 1;
    min-height: 0;
    width: 100%;
    object-fit: cover;
    border-radius: var(--radius-2);
    background: var(--color-surface);
  }
  p {
    text-align: center;
  }
  button {
    min-height: 2.75rem;
  }
</style>
