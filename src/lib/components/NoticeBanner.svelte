<script lang="ts">
  import type { TargetInfo } from "../ipc";
  import { noticeText } from "../messages";

  interface Props {
    target: TargetInfo | undefined;
    total: number;
  }
  let { target, total }: Props = $props();
</script>

{#if target && target.notices.length > 0}
  <div class="notices" role="note" aria-label="Before you convert">
    <ul>
      {#each target.notices as n (n.kind)}
        <li>{noticeText(n.kind, n.sourceIds.length, total)}</li>
      {/each}
    </ul>
  </div>
{/if}
{#if target && target.skipped.length > 0}
  <p class="skipped">
    {target.skipped.length} file{target.skipped.length === 1 ? " is" : "s are"} already in this format
    and will be skipped.
  </p>
{/if}

<style>
  .notices {
    background: var(--warning-bg);
    color: var(--warning-text);
    border-radius: var(--radius);
    padding: 0.5rem 1rem;
    margin-top: 1rem;
  }
  ul {
    margin: 0;
    padding-left: 1.1rem;
  }
  .skipped {
    color: var(--text-muted);
    margin: 0.5rem 0 0;
  }
</style>
