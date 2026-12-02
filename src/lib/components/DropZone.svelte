<script lang="ts">
  // FR-001: drag-and-drop plus a keyboard-accessible "Add files…" button.
  import { onMount } from "svelte";
  import { onFileDrop, pickFiles } from "../platform";

  interface Props {
    onadd: (paths: string[]) => void;
    disabled?: boolean;
  }
  let { onadd, disabled = false }: Props = $props();
  let over = $state(false);

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    onFileDrop((state, paths) => {
      over = state === "over";
      if (state === "drop" && paths.length > 0 && !disabled) onadd(paths);
    })
      .then((u) => {
        if (cancelled) u();
        else unlisten = u;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  });

  async function browse() {
    const paths = await pickFiles();
    if (paths.length > 0) onadd(paths);
  }
</script>

<section class="dropzone" class:over aria-labelledby="dropzone-title">
  <h2 id="dropzone-title">Add images or PDFs</h2>
  <p>Drag files or folders here, or</p>
  <button type="button" class="primary" onclick={browse} {disabled}>Add files…</button>
  <p class="hint">
    HEIC, WebP, AVIF, JPG, PNG, TIFF, GIF, SVG and PDF. Files never leave your computer.
  </p>
</section>

<style>
  .dropzone {
    border: 2px dashed var(--border);
    border-radius: calc(var(--radius) * 1.5);
    padding: 1.5rem;
    text-align: center;
    background: var(--surface);
  }
  .dropzone.over {
    border-color: var(--accent);
    border-style: solid;
    background: var(--surface-strong);
  }
  h2 {
    margin: 0 0 0.25rem;
    font-size: 1.1rem;
  }
  p {
    margin: 0.25rem 0 0.75rem;
  }
  .hint {
    color: var(--text-muted);
    font-size: 0.875rem;
    margin: 0.75rem 0 0;
  }
</style>
