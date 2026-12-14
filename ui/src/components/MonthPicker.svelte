<!-- Jump to any month of any year. -->
<script lang="ts">
  import { untrack } from "svelte";

  import { i18n } from "../i18n/index.svelte";

  let { month, onpick }: { month: Date; onpick: (month: Date) => void } = $props();

  let year = $state(untrack(() => month.getFullYear()));

  const name = (m: number) => new Date(2000, m, 1).toLocaleDateString(i18n.id, { month: "short" });
</script>

<div class="year">
  <button type="button" aria-label={i18n.t.calendar.previousYear} onclick={() => year--}>&lt;</button>
  <span>{year}</span>
  <button type="button" aria-label={i18n.t.calendar.nextYear} onclick={() => year++}>&gt;</button>
</div>
<div class="months">
  {#each { length: 12 }, m (m)}
    <button
      type="button"
      aria-pressed={year === month.getFullYear() && m === month.getMonth()}
      onclick={() => onpick(new Date(year, m, 1))}
    >
      {name(m)}
    </button>
  {/each}
</div>

<style>
  .year {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .months {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--space-1);
  }
  button[aria-pressed="true"] {
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
</style>
