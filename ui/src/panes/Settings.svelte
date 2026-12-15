<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { DiscoveryMode } from "../api";
  import type { WeekStart } from "../calendar";
  import { calendar, chooseTapAdds, chooseWeekStart, WEEK_STARTS } from "../calendarSettings.svelte";
  import { layout } from "../layout.svelte";
  import { storeReminders } from "../reminders";
  import { chooseSelector, SELECTORS, timeSelector, type Selector } from "../timeSelector.svelte";
  import { act, app } from "../state.svelte";
  import { chooseDateFormat, chooseLanguage, DATE_FORMATS, LANGUAGES, type DateFormat, type LanguageChoice } from "../i18n/index.svelte";
  import { chooseTheme, THEMES, themeChoice, type ThemeChoice } from "../theme";

  let choice = $state(themeChoice());
</script>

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
  <select value={i18n.dates} onchange={(e) => chooseDateFormat(e.currentTarget.value as DateFormat)}>
    {#each DATE_FORMATS as format (format)}
      <option value={format}>{format === "system" ? i18n.t.settings.followSystem : format}</option>
    {/each}
  </select>
</label>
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
  <input type="checkbox" bind:checked={app.reminders} onchange={() => storeReminders(app.reminders)} />
  {i18n.t.reminders.setting}
</label>
<p class="muted">{i18n.t.reminders.explained}</p>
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
<details>
  <summary>{i18n.t.settings.advanced}</summary>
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
  <p class="muted">{i18n.t.settings.logLater}</p>
</details>

<style>
  label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }
  summary {
    cursor: pointer;
    margin-bottom: var(--space-3);
  }
  label {
    flex-wrap: wrap;
  }
</style>
