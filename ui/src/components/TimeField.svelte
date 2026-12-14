<!-- A time typed as HH:MM. The colon comes by itself. -->
<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { addColon, parseTime } from "../itemForm";

  let { value = $bindable(), label, disabled = false }: { value: string; label: string; disabled?: boolean } = $props();

  function typed(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    // Not while deleting, or the colon could never be removed.
    const adding = (event as InputEvent).inputType === "insertText";
    value = adding ? addColon(input.value) : input.value;
    input.value = value;
  }

  /** "8" becomes "08:00"; what is no time stays, to be complained about. */
  const tidy = () => (value = parseTime(value) ?? value);
</script>

<input {value} aria-label={label} placeholder={i18n.t.form.time} inputmode="numeric" {disabled} oninput={typed} onblur={tidy} />

<style>
  input {
    width: 5.5em;
  }
</style>
