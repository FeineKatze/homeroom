<!-- When exactly to remind: so many days before, and at a time or
     so many hours or minutes before. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { MAX_REMIND_DAYS, type Reminder } from "../itemForm";
  import TimeField from "./TimeField.svelte";

  let { reminder = $bindable(), allDay }: { reminder: Reminder; allDay: boolean } = $props();
</script>

<div role="group" aria-label={i18n.t.remind.custom}>
  <input
    class="number"
    type="number"
    min="0"
    max={MAX_REMIND_DAYS}
    bind:value={() => reminder.days, (v) => (reminder.days = String(v ?? ""))}
    aria-label={i18n.t.remind.days}
  />
  <span>{i18n.t.remind.daysBefore}</span>
  {#if !allDay}
    <select bind:value={reminder.mode} aria-label={i18n.t.remind.mode}>
      <option value="before">{i18n.t.remind.and}</option>
      <option value="at">{i18n.t.remind.at}</option>
    </select>
  {:else}
    <span>{i18n.t.remind.at}</span>
  {/if}
  {#if reminder.mode === "at" || allDay}
    <TimeField bind:value={reminder.time} label={i18n.t.remind.time} />
  {:else}
    <input class="number" inputmode="decimal" bind:value={reminder.amount} aria-label={i18n.t.remind.amount} />
    <select bind:value={reminder.unit} aria-label={i18n.t.remind.unit}>
      <option value="hours">{i18n.t.remind.hoursBefore}</option>
      <option value="minutes">{i18n.t.remind.minutesBefore}</option>
    </select>
  {/if}
</div>

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
  }
  .number {
    width: 5em;
  }
</style>
