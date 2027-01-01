<!-- Logging in to WebUntis: optional. The password goes to the backend, which
     keeps it in the keystore; it is never shown again. -->
<script lang="ts">
  import { i18n } from "../../i18n/index.svelte";

  import { layout } from "../../layout.svelte";
  import { act, app, attempt } from "../../state.svelte";
  import UntisSend from "./UntisSend.svelte";

  let server = $state("");
  let school = $state("");
  let user = $state("");
  let password = $state("");
  let connecting = $state(false);
  let problem = $state("");
  /** Clicked once, and waiting for the second. */
  let armed = $state(false);

  /** The school's name is usually the first part of the server's: suggest it. */
  function suggestSchool() {
    if (school.trim()) return;
    const host = server.trim().replace(/^https?:\/\//, "").split(/[/?#]/)[0] ?? "";
    const first = host.split(".")[0] ?? "";
    if (host.includes(".")) school = first;
  }

  async function connect(event: SubmitEvent) {
    event.preventDefault();
    connecting = true;
    problem = "";
    const reason = await attempt((c) => c.connectUntis(server, school, user, password));
    connecting = false;
    if (reason) {
      problem = reason;
      password = "";
      return;
    }
    server = school = user = password = "";
  }

  function disconnect() {
    if (!armed) armed = true;
    else {
      armed = false;
      void act((c) => c.disconnectUntis());
    }
  }
</script>

<div class="untis" class:phone={layout.phone}>
  <p class="muted">{i18n.t.untis.explain}</p>
  {#if app.untis}
    <p role="status">{i18n.t.untis.connected(app.untis.user, app.untis.server)}</p>
    <button title={i18n.t.untis.disconnectHint} onclick={disconnect} onblur={() => (armed = false)}>
      {armed ? i18n.t.untis.confirmDisconnect : i18n.t.untis.disconnect}
    </button>
    <UntisSend />
  {:else}
    <form onsubmit={connect}>
      <label>
        {i18n.t.untis.server}
        <input
          bind:value={server}
          onblur={suggestSchool}
          placeholder={i18n.t.untis.serverHint}
          autocapitalize="none"
          autocomplete="off"
          spellcheck="false"
          required
        />
      </label>
      <label>
        {i18n.t.untis.school}
        <input
          bind:value={school}
          placeholder={i18n.t.untis.schoolHint}
          autocapitalize="none"
          autocomplete="off"
          spellcheck="false"
          required
        />
      </label>
      <label>
        {i18n.t.untis.user}
        <input bind:value={user} autocapitalize="none" autocomplete="username" spellcheck="false" required />
      </label>
      <label>
        {i18n.t.untis.password}
        <input type="password" bind:value={password} autocomplete="current-password" required />
      </label>
      <button disabled={connecting}>{connecting ? i18n.t.untis.connecting : i18n.t.untis.connect}</button>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    </form>
  {/if}
</div>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-width: 28rem;
  }
  /* The name above its field: server addresses need the width. */
  label {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .untis {
    margin-bottom: var(--space-4);
  }
  .phone button {
    width: 100%;
  }
</style>
