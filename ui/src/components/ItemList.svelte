<!-- A heading over a list that scrolls on its own. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import type { ItemPage } from "../api";
  import ItemRow from "./ItemRow.svelte";

  let {
    heading,
    kind,
    page,
    empty,
  }: { heading: string; kind: "task" | "event"; page: ItemPage; empty: string } = $props();
</script>

<section aria-label={heading}>
  <h2>{heading}</h2>
  <div class="scroll">
    {#if page.items.length}
      <ul>
        {#each page.items as item (`${item.id}/${item.date}`)}
          <ItemRow {item} {kind} />
        {/each}
      </ul>
      {#if page.total > page.items.length}
        <p class="muted">{i18n.t.lists.more(page.total - page.items.length)}</p>
      {/if}
    {:else}
      <p class="muted">{empty}</p>
    {/if}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  h2 {
    padding: var(--space-2) var(--space-4);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* Reaching the end must not scroll what is around it. */
    overscroll-behavior: contain;
    padding: 0 var(--space-4) var(--space-2);
  }
</style>
