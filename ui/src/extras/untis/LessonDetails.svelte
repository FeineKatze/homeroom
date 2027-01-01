<!-- Everything about a lesson, or about several that share a slot: a sheet from below on a phone, a small window
     on a PC. -->
<script lang="ts">
  import { onMount } from "svelte";

  import type { Lesson, Named } from "../../api";
  import { i18n } from "../../i18n/index.svelte";
  import { layout } from "../../layout.svelte";
  import { onBack } from "../../platform/back";

  let {
    lessons,
    when,
    onclose,
    fullNames,
  }: {
    lessons: Lesson[];
    when: string;
    onclose: () => void;
    /** Teachers' full names by their short ones, as far as they are known. */
    fullNames: Record<string, string>;
  } = $props();

  const t = $derived(i18n.t.untis);
  const full = (list: Named[]) => list.map((n) => n.long_name || n.name).join(", ");
  /** With what was there before, if it changed. */
  const people = (list: Named[], key: "name" | "long_name", known: Record<string, string> = {}) =>
    list
      .map((n) => {
        if (!n.instead_of) return n[key] || n.name;
        const was = known[n.instead_of] ?? n.instead_of;
        return n.name === "---" ? t.wasDropped(was) : t.insteadOf(n[key] || n.name, was);
      })
      .join(", ");
  const title = (lesson: Lesson) => full(lesson.subjects) || lesson.activity || t.lesson;
  const rows = (lesson: Lesson) =>
    [
      [t.time, `${when}, ${lesson.start}–${lesson.end}`],
      [t.status, lesson.status === "regular" ? "" : t[lesson.status]],
      [t.teacher, people(lesson.teachers, "long_name", fullNames)],
      [t.room, people(lesson.rooms, "name")],
      [t.classes, lesson.classes.map((c) => c.name).join(", ")],
      [t.activity, lesson.activity],
      [t.substitution, lesson.substitution],
      [t.note, lesson.text],
    ].filter(([, value]) => value);

  let close: HTMLButtonElement;
  onMount(() => {
    close.focus();
    return onBack(onclose);
  });
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && onclose()} />

<!-- Tapping beside it closes it; the button inside does the same for a keyboard. -->
<div class="backdrop" role="presentation" onclick={onclose}></div>
<div class="sheet" class:phone={layout.phone} role="dialog" aria-label={lessons.map(title).join(", ")}>
  {#each lessons as lesson, i (i)}
    <h2>{title(lesson)}</h2>
    <dl>
      {#each rows(lesson) as [name, value] (name)}
        <dt class="muted">{name}</dt>
        <dd>{value}</dd>
      {/each}
    </dl>
  {/each}
  <button bind:this={close} onclick={onclose}>{t.close}</button>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 20;
    background: var(--color-bg);
    opacity: 0.6;
  }
  .sheet {
    position: fixed;
    z-index: 21;
    top: 50%;
    left: 50%;
    translate: -50% -50%;
    width: min(24rem, 90vw);
    max-height: 85dvh;
    overflow-y: auto;
    padding: var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-2);
    background: var(--color-surface);
  }
  .sheet.phone {
    top: auto;
    bottom: 0;
    left: 0;
    translate: none;
    width: 100%;
    box-sizing: border-box;
    padding-bottom: calc(var(--space-4) + var(--safe-bottom));
    border-width: 1px 0 0;
    border-radius: var(--radius-2) var(--radius-2) 0 0;
  }
  h2 {
    margin: 0 0 var(--space-3);
    font-size: 1.2rem;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-1) var(--space-3);
    margin: 0 0 var(--space-4);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  button {
    width: 100%;
  }
</style>
