<!-- Tasks above, events below, each with its own half and its own scrolling. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import ItemList from "../components/ItemList.svelte";
  import { app, EVENT_DAYS } from "../state.svelte";
</script>

<div>
  <ItemList heading={i18n.t.lists.tasks} kind="task" page={app.tasks} empty={i18n.t.lists.noTasks} />
  <ItemList heading={i18n.t.lists.events} kind="event" page={app.events} empty={i18n.t.lists.noEvents(EVENT_DAYS)} />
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
