<!-- The last log lines of the backend, for finding out why something does not
     connect. Lines with an error are marked. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { onMount, tick } from "svelte";

  import { api, type LogLine } from "../api";

  const KEEP = 300;

  let lines = $state<LogLine[]>([]);
  let open = $state(false);
  let list = $state<HTMLElement>();

  const same = (a: LogLine, b: LogLine) => a.time === b.time && a.message === b.message;

  /** Follows the end, but only if the reader is already there. */
  async function add(more: LogLine[]) {
    const atEnd = !list || list.scrollHeight - list.scrollTop - list.clientHeight < 24;
    lines = [...lines, ...more].slice(-KEEP);
    if (atEnd) {
      await tick();
      if (list) list.scrollTop = list.scrollHeight;
    }
  }

  onMount(() => {
    // Listen first, then fetch, so that nothing falls between: the lines that
    // arrive meanwhile are added unless the fetch already has them.
    let held: LogLine[] | undefined = [];
    const stop = api.events.onLog((line) => (held ? held.push(line) : void add([line])));
    void api.commands.logLines().then((fetched) => {
      const rest = held!.filter((line) => !fetched.some((f) => same(f, line)));
      held = undefined;
      void add([...fetched, ...rest]);
    });
    return () => void stop.then((s) => s());
  });

  const clock = (ms: number) => (ms ? new Date(ms).toLocaleTimeString(i18n.id, { hour12: false }) : "");
</script>

<details bind:open>
  <summary>{i18n.t.log.heading}</summary>
  {#if lines.length}
    <ol bind:this={list} aria-label={i18n.t.log.heading}>
      {#each lines as line, i (i)}
        <li class:error={line.error}>
          <span class="time">{clock(line.time)}</span>
          {#if line.error}<span class="sr">{i18n.t.log.error}</span>{/if}
          {line.message}
        </li>
      {/each}
    </ol>
  {:else}
    <p class="muted">{i18n.t.log.none}</p>
  {/if}
</details>

<style>
  details {
    margin-bottom: var(--space-4);
  }
  summary {
    cursor: pointer;
    margin-bottom: var(--space-2);
  }
  ol {
    /* The containing block of the hidden words below, so that they are clipped with the list
       and cannot make the whole page longer. */
    position: relative;
    max-height: 18rem;
    margin: 0;
    padding: var(--space-2);
    overflow: auto;
    list-style: none;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-1);
    font-family: var(--font-mono);
    font-size: 0.8rem;
    overflow-wrap: anywhere;
  }
  li {
    padding: 1px 0;
  }
  .time {
    color: var(--color-muted);
  }
  .error {
    color: var(--color-danger);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
