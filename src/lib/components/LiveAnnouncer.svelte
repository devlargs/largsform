<script lang="ts">
  // Polite live region for progress, completion and errors (FR-030).
  import { store } from "../state.svelte";

  let message = $state("");

  $effect(() => {
    const { text, seq } = store.announcement;
    // Clear first so screen readers announce repeated identical messages.
    message = "";
    const t = setTimeout(() => (message = text), 50);
    void seq;
    return () => clearTimeout(t);
  });
</script>

<div class="visually-hidden" role="status" aria-live="polite" aria-atomic="true">{message}</div>
