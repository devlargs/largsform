<script lang="ts">
  // Radio group of available output formats, accessible name "Convert to" (FR-010).
  import { FORMAT_LABELS, type OutputFormat, type TargetInfo } from "../ipc";

  interface Props {
    targets: TargetInfo[];
    value: OutputFormat | null;
    total: number;
    disabled?: boolean;
    onchange: (f: OutputFormat) => void;
  }
  let { targets, value, total, disabled = false, onchange }: Props = $props();
</script>

<fieldset class="picker" {disabled}>
  <legend>Convert to</legend>
  {#if targets.length === 0}
    <p class="empty">Add a file to see the formats it can be converted to.</p>
  {:else}
    <div class="options">
      {#each targets as t (t.format)}
        <label class="option" class:selected={value === t.format}>
          <input
            type="radio"
            name="target"
            value={t.format}
            checked={value === t.format}
            onchange={() => onchange(t.format)}
          />
          <span class="label">{FORMAT_LABELS[t.format]}</span>
          {#if total > 1 && t.applicableTo.length < total}
            <span class="sub">{t.applicableTo.length} of {total} files</span>
          {/if}
        </label>
      {/each}
    </div>
  {/if}
</fieldset>

<style>
  .picker {
    border: none;
    padding: 0;
    margin: 1.25rem 0 0;
  }
  legend {
    font-weight: 600;
    margin-bottom: 0.5rem;
  }
  .options {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .option {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 5rem;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    cursor: pointer;
    position: relative;
  }
  .option.selected {
    border-color: var(--accent);
    background: var(--surface-strong);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .option:has(input:focus-visible) {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }
  input {
    position: absolute;
    opacity: 0;
    width: 1px;
    height: 1px;
  }
  .label {
    font-weight: 600;
  }
  .sub {
    font-size: 0.75rem;
    color: var(--text-muted);
  }
  .empty {
    color: var(--text-muted);
    margin: 0;
  }
</style>
