<script lang="ts">
  import FileRow from "./FileRow.svelte";
  import type { Row } from "../state.svelte";

  interface Props {
    rows: Row[];
    busy: boolean;
    onremove: (id: number) => void;
    oncancel?: (id: number) => void;
  }
  let { rows, busy, onremove, oncancel }: Props = $props();
  let rowRefs: Record<number, { focusOpen: () => void } | undefined> = $state({});

  export function focusOpen(id: number) {
    rowRefs[id]?.focusOpen();
  }
</script>

<section aria-labelledby="files-title">
  <h2 id="files-title">Files <span class="count">({rows.length})</span></h2>
  <ul class="list">
    {#each rows as row (row.file.id)}
      <FileRow bind:this={rowRefs[row.file.id]} {row} {busy} {onremove} {oncancel} />
    {/each}
  </ul>
</section>

<style>
  h2 {
    font-size: 1rem;
    margin: 1.25rem 0 0.5rem;
  }
  .count {
    color: var(--text-muted);
    font-weight: normal;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--surface-strong);
    border-radius: var(--radius);
  }
</style>
