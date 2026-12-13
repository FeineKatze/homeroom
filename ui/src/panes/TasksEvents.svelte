<!-- Tasks above, events below, each with its own half and its own scrolling. -->
<script lang="ts">
  import ItemList from "../components/ItemList.svelte";
  import { app } from "../state.svelte";
</script>

<div>
  <ItemList heading="Tasks" kind="task" page={app.tasks} empty="No tasks." />
  <ItemList heading="Events" kind="event" page={app.events} empty="Nothing in the next 60 days." />
</div>

<style>
  div {
    display: grid;
    grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
    height: 100%;
  }
  div > :global(section:first-child) {
    border-bottom: 2px solid var(--color-border);
  }
</style>
