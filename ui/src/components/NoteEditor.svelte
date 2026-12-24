<!-- The text of one note. It saves by itself, and takes in what other devices
     write while it is open. Mounted anew for each note. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { onMount, untrack } from "svelte";

  import { api, toAppError, type Note } from "../api";
  import { moveCursor } from "../cursor";
  import { app, load } from "../state.svelte";

  let {
    id,
    focus = false,
    ondiscard,
  }: {
    id: string;
    focus?: boolean;
    /** A note just made (`focus`) was left with nothing written in it. */
    ondiscard?: (id: string) => void;
  } = $props();

  /** The note of this editor. `id` itself must not be read later: it is the
      chosen note's, which by the last save may be another one. */
  const noteId = untrack(() => id);
  /** Whether this note was only just made, which is when it is typed into at once. */
  const created = untrack(() => focus);

  /** How long typing has to pause before saving. */
  const PAUSE_MS = 800;
  /** How long after a failed save it is tried again. */
  const RETRY_MS = 2000;

  let area = $state<HTMLTextAreaElement>();
  let loaded = $state(false);
  let problem = $state("");
  /** What is in the editor. */
  let text = "";
  /** The text at `version`: what the editor last agreed on with the backend. */
  let saved = "";
  let version = "";
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The note has been left: what goes wrong is said across the top. */
  let gone = false;
  let said = "";
  // One exchange with the backend at a time, so that answers stay in order.
  let queue = Promise.resolve();

  /** Show what the backend has, keeping the cursor where it was. */
  function show(note: Note) {
    version = note.version;
    saved = note.text;
    if (area && area.value !== note.text) {
      const { value, selectionStart, selectionEnd, scrollTop } = area;
      area.value = note.text;
      area.setSelectionRange(
        moveCursor(value, note.text, selectionStart),
        moveCursor(value, note.text, selectionEnd),
      );
      area.scrollTop = scrollTop;
    }
    text = note.text;
  }

  async function exchange() {
    const sent = text;
    try {
      if (!loaded) return;
      if (sent !== saved) {
        const answer = await api.commands.saveNote(noteId, sent, version);
        if (text === sent) show(answer.note);
        else {
          // Typed on meanwhile: the next save starts from what was sent.
          saved = sent;
          version = answer.base;
        }
        await load("notes");
      } else {
        const note = await api.commands.getNote(noteId);
        // Text typed during the call still belongs to the old version.
        if (text === sent) show(note);
      }
      problem = "";
      if (said && app.notice?.message === said) app.notice = undefined;
    } catch (e) {
      const error = toAppError(e);
      // Gone for good on another device; the list is about to drop it.
      if (error.code === "not_found") return;
      problem = i18n.t.notes.notSaved(error.message);
      if (gone && sent !== saved) app.notice = { code: error.code, message: (said = problem) };
      clearTimeout(timer);
      // Nothing to keep trying for once it is left with all of it saved.
      if (!gone || sent !== saved) timer = setTimeout(sync, RETRY_MS);
    }
  }

  function sync() {
    clearTimeout(timer);
    queue = queue.then(exchange);
  }

  function typed() {
    text = area!.value;
    clearTimeout(timer);
    timer = setTimeout(sync, PAUSE_MS);
  }

  onMount(() => {
    const stop = api.events.onTasksChanged(() => sync());
    queue = queue.then(async () => {
      try {
        const note = await api.commands.getNote(noteId);
        loaded = true;
        show(note);
        if (focus) queueMicrotask(() => area?.focus());
      } catch (e) {
        problem = toAppError(e).message;
      }
    });
    const hidden = () => document.visibilityState === "hidden" && sync();
    document.addEventListener("visibilitychange", hidden);
    return () => {
      // Whatever was typed last is saved on the way out.
      gone = true;
      sync();
      if (created && !text.trim()) ondiscard?.(noteId);
      document.removeEventListener("visibilitychange", hidden);
      void stop.then((s) => s());
    };
  });
</script>

{#if problem}<p role="alert">{problem}</p>{/if}
<textarea
  bind:this={area}
  aria-label={i18n.t.notes.text}
  placeholder={i18n.t.notes.write}
  disabled={!loaded}
  oninput={typed}
  onblur={sync}
></textarea>

<style>
  p {
    color: var(--color-danger);
  }
  textarea {
    flex: 1;
    min-height: 8rem;
    width: 100%;
    resize: none;
  }
</style>
