<script lang="ts">
  import { FORMAT_LABELS, openOutput, revealOutput } from "../ipc";
  import { formatBytes } from "../messages";
  import { thumbnailSrc } from "../platform";
  import { STATUS_LABELS, type Row } from "../state.svelte";

  interface Props {
    row: Row;
    busy: boolean;
    onremove: (id: number) => void;
    oncancel?: (id: number) => void;
  }
  let { row, busy, onremove, oncancel }: Props = $props();
  let showDetail = $state(false);
  let openButton = $state<HTMLButtonElement | null>(null);

  const THUMB_FORMATS = new Set(["jpg", "png", "gif", "webp", "avif", "svg"]);
  let thumb = $derived(THUMB_FORMATS.has(row.file.format) ? thumbnailSrc(row.file.path) : null);
  let thumbFailed = $state(false);
  let percent = $derived(Math.round(row.progress * 100));
  let firstOutput = $derived(row.outputs[0]);

  export function focusOpen() {
    openButton?.focus();
  }

  function dimensions(): string {
    const f = row.file;
    const parts = [];
    if (f.width && f.height) parts.push(`${f.width}×${f.height}`);
    if (f.pageCount) parts.push(`${f.pageCount} page${f.pageCount === 1 ? "" : "s"}`);
    parts.push(formatBytes(f.sizeBytes));
    return parts.join(" · ");
  }
</script>

<li class="row" data-status={row.status}>
  <div class="thumb" aria-hidden="true">
    {#if thumb && !thumbFailed}
      <img src={thumb} alt="" loading="lazy" onerror={() => (thumbFailed = true)} />
    {:else}
      <span class="format-icon">{FORMAT_LABELS[row.file.format]}</span>
    {/if}
  </div>

  <div class="info">
    <span class="name">{row.file.name}</span>
    <span class="meta">{FORMAT_LABELS[row.file.format]} · {dimensions()}</span>
    {#if row.status === "converting"}
      <progress max="100" value={percent} aria-label={`Converting ${row.file.name}`}>
        {percent}%
      </progress>
    {/if}
    {#if row.error}
      <p class="error">{row.error.message}</p>
      {#if row.error.detail}
        <button
          type="button"
          class="link"
          aria-expanded={showDetail}
          onclick={() => (showDetail = !showDetail)}
        >
          {showDetail ? "Hide details" : "Show details"}
        </button>
        {#if showDetail}<pre class="detail">{row.error.detail}</pre>{/if}
      {/if}
    {/if}
    {#if row.status === "done" && row.outputs.length > 1}
      <span class="meta">{row.outputs.length} files created</span>
    {/if}
  </div>

  <span class="badge" data-status={row.status}>{STATUS_LABELS[row.status]}</span>

  <div class="actions">
    {#if row.status === "done" && firstOutput}
      <button
        type="button"
        bind:this={openButton}
        onclick={() => openOutput(firstOutput.path)}
        aria-label={`Open converted ${row.file.name}`}
      >
        Open
      </button>
      <button
        type="button"
        onclick={() => revealOutput(firstOutput.path)}
        aria-label={`Show converted ${row.file.name} in folder`}
      >
        Show in folder
      </button>
    {/if}
    {#if busy && oncancel && (row.status === "waiting" || row.status === "converting")}
      <button
        type="button"
        onclick={() => oncancel(row.file.id)}
        aria-label={`Cancel ${row.file.name}`}
      >
        Cancel
      </button>
    {/if}
    {#if !busy}
      <button
        type="button"
        class="remove"
        onclick={() => onremove(row.file.id)}
        aria-label={`Remove ${row.file.name}`}
      >
        Remove
      </button>
    {/if}
  </div>
</li>

<style>
  .row {
    display: grid;
    grid-template-columns: 3rem 1fr auto auto;
    gap: 0.75rem;
    align-items: center;
    padding: 0.6rem 0.75rem;
    border-bottom: 1px solid var(--surface-strong);
  }
  .thumb {
    width: 3rem;
    height: 3rem;
    display: grid;
    place-items: center;
    background: var(--surface-strong);
    border-radius: 6px;
    overflow: hidden;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .format-icon {
    font-size: 0.7rem;
    font-weight: 700;
    color: var(--text-muted);
  }
  .info {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    color: var(--text-muted);
    font-size: 0.875rem;
  }
  progress {
    width: 100%;
    margin-top: 0.25rem;
  }
  .error {
    color: var(--danger);
    margin: 0.25rem 0 0;
  }
  .detail {
    font-size: 0.75rem;
    white-space: pre-wrap;
    background: var(--surface);
    padding: 0.5rem;
    border-radius: 6px;
  }
  .link {
    border: none;
    background: none;
    padding: 0;
    min-height: auto;
    text-decoration: underline;
    color: var(--accent);
    align-self: flex-start;
  }
  .badge {
    font-size: 0.8rem;
    font-weight: 600;
    padding: 0.15rem 0.55rem;
    border-radius: 999px;
    border: 1px solid var(--border);
  }
  .badge[data-status="done"] {
    color: var(--success);
    border-color: var(--success);
  }
  .badge[data-status="failed"] {
    color: var(--danger);
    border-color: var(--danger);
  }
  .actions {
    display: flex;
    gap: 0.4rem;
  }
</style>
