<script lang="ts">
  import { i18n } from "../i18n/index.svelte";

  import { app, view } from "../state.svelte";
</script>

{#if app.untis}
  <p>{i18n.t.untis.paneUser(app.untis.user)}</p>
  <p class="muted">{i18n.t.untis.nextStep}</p>
{:else}
  <p>{i18n.t.untis.setUp}</p>
  <p class="muted">{i18n.t.untis.setUpHint}</p>
  <button onclick={() => (view.left = "settings")}>{i18n.t.untis.openSettings}</button>
{/if}
