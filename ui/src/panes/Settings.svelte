<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { api, type DiscoveryMode } from "../api";
  import type { WeekStart } from "../calendar";
  import { calendar, chooseTapAdds, chooseWeekStart, WEEK_STARTS } from "../calendarSettings.svelte";
  import DebugLog from "../components/DebugLog.svelte";
  import Presets from "../components/Presets.svelte";
  import UntisSetup from "../extras/untis/UntisSetup.svelte";
  import { backgroundSync, canSyncInBackground } from "../backgroundSync";
  import { applyKeepRunning, canKeepRunning, storeKeepRunning } from "../keepRunning";
  import { layout } from "../layout.svelte";
  import { allowNotifications, notify, type NotifyState } from "../platform/notify";
  import { sendReminderOptions } from "../reminderOptions";
  import { storeReminders } from "../reminders";
  import TabEditor from "../components/TabEditor.svelte";
  import { available, type TabId } from "../tabs.svelte";
  import { chooseStartTab, startingTab, startTabs } from "../startTab.svelte";
  import { chooseSelector, SELECTORS, timeSelector, type Selector } from "../timeSelector.svelte";
  import { act, app } from "../state.svelte";
  import { chooseDateFormat, chooseLanguage, DATE_FORMATS, LANGUAGES, type DateFormat, type LanguageChoice } from "../i18n/index.svelte";
  import { chooseTheme, THEMES, themeChoice, type ThemeChoice } from "../theme";

  let choice = $state(themeChoice());

  /** Known once reminders were switched on or a test was asked for. */
  let notifications = $state<NotifyState>();
  /** A problem is said next to what was used last: the switch or the test. */
  let tested = $state(false);

  async function switchReminders() {
    tested = false;
    storeReminders(app.reminders);
    sendReminderOptions(app.reminders);
    notifications = app.reminders ? await allowNotifications() : undefined;
  }

  async function testNotification() {
    tested = true;
    notifications = await allowNotifications();
    if (notifications === "granted") await notify(i18n.t.reminders.testTitle, i18n.t.reminders.testBody);
  }

  let noTray = $state(false);
  /** As the system has it. */
  let atLogin = $state(false);
  let loginFailed = $state(false);
  if (canKeepRunning()) void api.commands.autostart(null).then((on) => (atLogin = on));

  let inBackground = $state(false);
  let notificationsRefused = $state(false);
  if (canSyncInBackground()) void backgroundSync(null).then((on) => (inBackground = on));

  // The Stop button of its notification changes it while this is open, and
  // pulling the notifications down does not leave the app.
  $effect(() => {
    if (!canSyncInBackground()) return;
    const refresh = () => {
      if (document.visibilityState === "visible") void backgroundSync(null).then((on) => (inBackground = on));
    };
    document.addEventListener("visibilitychange", refresh);
    const timer = setInterval(refresh, 2000);
    return () => {
      document.removeEventListener("visibilitychange", refresh);
      clearInterval(timer);
    };
  });

  async function switchInBackground() {
    const wanted = inBackground;
    // The permanent notification is only seen if notifications are allowed.
    notificationsRefused = wanted && (await allowNotifications()) !== "granted";
    inBackground = await backgroundSync(wanted);
  }

  async function switchAtLogin() {
    const wanted = atLogin;
    atLogin = await api.commands.autostart(wanted);
    loginFailed = atLogin !== wanted;
  }

  async function switchKeepRunning() {
    const on = app.keepRunning;
    const ok = await applyKeepRunning(on);
    noTray = on && !ok;
    if (noTray) app.keepRunning = false;
    storeKeepRunning(app.keepRunning);
  }

  const starts = $derived(available(startTabs(layout.phone), !!app.untis));
  const tabName = (tab: TabId) => (tab === "lists" && layout.phone ? i18n.t.phone.tasks : i18n.t.tabs[tab].title);

  /** Asked for once already: the next press erases. */
  let erasing = $state(false);

  function erase() {
    erasing = false;
    void act((c) => c.eraseAll());
  }
</script>

<!-- The sections and their titles are the same on phone and PC. Only settings that
     make sense on one of them are left out on the other. -->
{#snippet group(title: string)}
  <h2 class="group">{title}</h2>
{/snippet}

{#snippet advanced()}
  <label>
    {i18n.t.settings.discovery}
    <select
      value={app.snapshot?.discovery}
      onchange={(e) => {
        const mode = e.currentTarget.value as DiscoveryMode;
        void act((c) => c.setDiscovery(mode));
      }}
    >
      <option value="lan">{i18n.t.settings.lanOnly}</option>
      <option value="auto">{i18n.t.settings.auto}</option>
      <option value="known">{i18n.t.settings.known}</option>
    </select>
  </label>
  <p class="muted">{i18n.t.settings.discoveryExplained}</p>
  <label>
    {i18n.t.time.setting}
    <select value={timeSelector.kind} onchange={(e) => chooseSelector(e.currentTarget.value as Selector)}>
      {#each SELECTORS as kind (kind)}
        <option value={kind}>{i18n.t.time.kinds[kind]}</option>
      {/each}
    </select>
  </label>
  {#if app.reminders}
    <button class="test" onclick={testNotification}>{i18n.t.reminders.test}</button>
    {#if tested}{@render notifyProblem()}{/if}
  {/if}
  <DebugLog />
{/snippet}

{#snippet notifyProblem()}
  {#if notifications === "denied"}
    <p class="problem" role="alert">{i18n.t.reminders.denied}</p>
  {:else if notifications === "unavailable"}
    <p class="muted" role="status">{i18n.t.reminders.unavailable}</p>
  {/if}
{/snippet}

<div class="settings" class:phone={layout.phone}>
  {@render group(i18n.t.settings.groups.general)}
  <label>
    {i18n.t.settings.language}
    <select value={i18n.choice} onchange={(e) => chooseLanguage(e.currentTarget.value as LanguageChoice)}>
      <option value="system">{i18n.t.settings.followSystem}</option>
      {#each LANGUAGES as language (language.id)}
        <option value={language.id}>{language.name}</option>
      {/each}
    </select>
  </label>
  <label>
    {i18n.t.settings.dateFormat}
    <select value={i18n.dates} onchange={(e) => {
        chooseDateFormat(e.currentTarget.value as DateFormat);
        sendReminderOptions(app.reminders);
      }}>
      {#each DATE_FORMATS as format (format)}
        <option value={format}>{format === "system" ? i18n.t.settings.followSystem : format}</option>
      {/each}
    </select>
  </label>
  <label>
    {i18n.t.settings.theme}
    <select bind:value={choice} onchange={() => chooseTheme(choice as ThemeChoice)}>
      <option value="system">{i18n.t.settings.followSystem}</option>
      {#each THEMES as theme (theme.id)}
        <option value={theme.id}>{i18n.t.settings.themes[theme.id]}</option>
      {/each}
    </select>
  </label>
  <label>
    {i18n.t.settings.startTab}
    <select value={starts.find((t) => t === startingTab(layout.phone)) ?? starts[0]} onchange={(e) => chooseStartTab(e.currentTarget.value)}>
      {#each starts as tab (tab)}
        <option value={tab}>{tabName(tab)}</option>
      {/each}
    </select>
  </label>

  {#if canKeepRunning()}
    <label>
      <input type="checkbox" bind:checked={app.keepRunning} onchange={switchKeepRunning} />
      {i18n.t.tray.setting}
    </label>
    <p class="muted">{i18n.t.tray.explained}</p>
    {#if noTray}<p class="problem" role="alert">{i18n.t.tray.unavailable}</p>{/if}
    <label>
      <input type="checkbox" bind:checked={atLogin} onchange={switchAtLogin} />
      {i18n.t.tray.atLogin}
    </label>
    <p class="muted">{i18n.t.tray.atLoginExplained}</p>
    {#if loginFailed}<p class="problem" role="alert">{i18n.t.tray.atLoginFailed}</p>{/if}
  {/if}

  {#if canSyncInBackground()}
    <label>
      <input type="checkbox" bind:checked={inBackground} onchange={switchInBackground} />
      {i18n.t.sync.setting}
    </label>
    <p class="muted">{i18n.t.sync.explained}</p>
    {#if notificationsRefused}<p class="problem" role="alert">{i18n.t.reminders.denied}</p>{/if}
    {#if inBackground}
      <p class="muted">{i18n.t.sync.battery}</p>
      <button class="test" onclick={() => void api.commands.openAppSettings()}>{i18n.t.sync.openSettings}</button>
    {/if}
  {/if}

  {@render group(i18n.t.settings.groups.tabs)}
  <TabEditor />

  {@render group(i18n.t.settings.groups.calendar)}
  <label>
    {i18n.t.calendar.weekStart}
    <select value={calendar.weekStart} onchange={(e) => chooseWeekStart(Number(e.currentTarget.value) as WeekStart)}>
      {#each WEEK_STARTS as day (day)}
        <option value={day}>{i18n.t.calendar.dayNames[day]}</option>
      {/each}
    </select>
  </label>
  {#if layout.phone}
    <label>
      <input type="checkbox" checked={calendar.tapAdds} onchange={(e) => chooseTapAdds(e.currentTarget.checked)} />
      {i18n.t.settings.tapAdds}
    </label>
  {/if}

  {@render group(i18n.t.settings.groups.reminders)}
  <label>
    <input type="checkbox" bind:checked={app.reminders} onchange={switchReminders} />
    {i18n.t.reminders.setting}
  </label>
  <p class="muted lines">{i18n.t.reminders.explained}</p>
  {#if app.reminders && !tested}{@render notifyProblem()}{/if}

  <label>
    <input
      type="checkbox"
      checked={app.notifyOnStart}
      onchange={(e) => {
        const on = e.currentTarget.checked;
        void act((c) => c.setNotifyOnStart(on));
      }}
    />
    {i18n.t.reminders.atStartDefault}
  </label>
  <p class="muted lines">{i18n.t.reminders.atStartShared}</p>

  {@render group(i18n.t.settings.groups.extras)}
  <label>
    <input
      type="checkbox"
      checked={app.untisOn}
      onchange={(e) => {
        const on = e.currentTarget.checked;
        void act((c) => c.setUntisOn(on));
      }}
    />
    {i18n.t.untis.enable}
  </label>
  <p class="muted">{i18n.t.untis.enableHint}</p>
  {#if app.untisOn}<UntisSetup />{/if}

  {@render group(i18n.t.settings.groups.deleted)}
  <label>
    {i18n.t.trash.setting}
    <select
      value={app.trashDays}
      onchange={(e) => {
        const days = Number(e.currentTarget.value);
        void act((c) => c.setTrashDays(days));
      }}
    >
      {#each [0, 7, 30, 90] as days (days)}
        <option value={days}>{days ? i18n.t.trash.days(days) : i18n.t.trash.never}</option>
      {/each}
    </select>
  </label>
  <p class="muted">{i18n.t.trash.shared}</p>

  <!-- On the PC the presets are with the add forms, in Manage. -->
  {#if layout.phone}
    {@render group(i18n.t.settings.groups.presets)}
    <Presets />
  {/if}

  {@render group(i18n.t.settings.advanced)}
  {@render advanced()}

  {@render group(i18n.t.settings.groups.danger)}
  <p class="muted">{i18n.t.erase.explained}</p>
  {#if erasing}
    <p class="problem" role="alert">{i18n.t.erase.warning}</p>
    <div class="confirm">
      <button onclick={() => (erasing = false)}>{i18n.t.common.cancel}</button>
      <button class="danger" onclick={erase}>{i18n.t.erase.confirm}</button>
    </div>
  {:else}
    <button class="danger" onclick={() => (erasing = true)}>{i18n.t.erase.button}</button>
  {/if}
</div>

<style>
  .confirm {
    display: flex;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }
  .danger {
    border-color: var(--color-danger);
    color: var(--color-danger);
  }
  .danger:hover {
    border-color: var(--color-danger);
    background: var(--color-danger-bg);
    color: var(--color-danger);
  }
  /* A row for each setting: its name on the left, the control in a column of
     its own on the right, the same width for all. */
  label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
    max-width: 32rem;
    min-height: 2.25rem;
    margin-bottom: var(--space-2);
  }
  label select {
    flex: 0 0 55%;
    min-width: 0;
  }
  /* The box at the end of its row. */
  label:has(> input[type="checkbox"]) {
    flex-direction: row-reverse;
  }
  input[type="checkbox"] {
    flex: none;
    margin: 0;
  }
  p {
    max-width: 32rem;
    margin: calc(var(--space-1) * -1) 0 var(--space-3);
  }

  .test {
    margin-bottom: var(--space-2);
  }
  .lines {
    white-space: pre-line;
  }

  /* Small headings over the groups, on phone and PC. */
  .group {
    margin: var(--space-5) 0 var(--space-2);
    color: var(--color-muted);
    font-size: 0.85rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  /* A line between the groups, like the one under the tabs. */
  .group:not(:first-child) {
    padding-top: var(--space-4);
    border-top: 1px solid var(--color-border);
  }
  .group:first-child {
    margin-top: 0;
  }
  /* Bigger, for a finger. */
  .phone label {
    min-height: 2.75rem;
  }
  .phone label select {
    min-height: 2.75rem;
  }
  .phone input[type="checkbox"] {
    width: 1.5rem;
    height: 1.5rem;
  }
  .phone :global(input:not([type="checkbox"])),
  .phone :global(button) {
    min-height: 2.75rem;
  }
  .phone :global(input[type="color"]) {
    width: 2.75rem;
    padding: var(--space-1);
  }
</style>
