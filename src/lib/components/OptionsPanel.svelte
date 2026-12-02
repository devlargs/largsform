<script lang="ts">
  import type { OptionKind } from "../ipc";
  import { pickFolder } from "../platform";
  import type { Options } from "../state.svelte";

  interface Props {
    kinds: OptionKind[];
    options: Options;
    disabled?: boolean;
  }
  let { kinds, options = $bindable(), disabled = false }: Props = $props();

  async function chooseFolder() {
    const dir = await pickFolder();
    if (dir) options.outputDir = dir;
  }

  function clampQuality(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    options.quality = Number.isFinite(v) ? Math.min(100, Math.max(1, Math.round(v))) : 90;
  }
</script>

<section class="options" aria-labelledby="options-title">
  <h2 id="options-title" class="visually-hidden">Options</h2>

  {#if kinds.includes("quality")}
    <div class="field">
      <label for="quality-range">Quality</label>
      <div class="quality">
        <input
          id="quality-range"
          type="range"
          min="1"
          max="100"
          bind:value={options.quality}
          {disabled}
          aria-describedby="quality-hint"
        />
        <input
          type="number"
          min="1"
          max="100"
          value={options.quality}
          onchange={clampQuality}
          {disabled}
          aria-label="Quality value"
        />
      </div>
      <span id="quality-hint" class="hint">
        Higher keeps more detail; lower makes smaller files.
      </span>
    </div>
  {/if}

  {#if kinds.includes("pdfDpi")}
    <div class="field">
      <label for="pdf-dpi">PDF page resolution</label>
      <select id="pdf-dpi" bind:value={options.pdfDpi} {disabled}>
        <option value={72}>Screen (72 DPI)</option>
        <option value={150}>Standard (150 DPI)</option>
        <option value={300}>Print (300 DPI)</option>
      </select>
    </div>
  {/if}

  {#if kinds.includes("svgScale")}
    <div class="field">
      <label for="svg-scale">SVG size</label>
      <select id="svg-scale" bind:value={options.svgScale} {disabled}>
        <option value={1}>1×</option>
        <option value={2}>2×</option>
        <option value={4}>4×</option>
      </select>
    </div>
  {/if}

  {#if kinds.includes("pdfLayout")}
    <fieldset class="field" {disabled}>
      <legend>PDF pages</legend>
      <label>
        <input type="radio" bind:group={options.pdfLayout} value="combine" /> One PDF with all images
      </label>
      <label>
        <input type="radio" bind:group={options.pdfLayout} value="separate" /> One PDF per image
      </label>
    </fieldset>
  {/if}

  <fieldset class="field" {disabled}>
    <legend>Save to</legend>
    <label>
      <input
        type="radio"
        name="output-dir"
        checked={options.outputDir === null}
        onchange={() => (options.outputDir = null)}
      />
      Same folder as each file
    </label>
    <div class="folder">
      <label>
        <input
          type="radio"
          name="output-dir"
          checked={options.outputDir !== null}
          onchange={chooseFolder}
        />
        {options.outputDir ? options.outputDir : "Another folder"}
      </label>
      <button type="button" onclick={chooseFolder} {disabled}>Choose folder…</button>
    </div>
  </fieldset>
</section>

<style>
  .options {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem 2rem;
    margin-top: 1rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    border: none;
    padding: 0;
    margin: 0;
  }
  label,
  legend {
    font-weight: 600;
  }
  fieldset label {
    font-weight: normal;
  }
  .quality {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .quality input[type="number"] {
    width: 4.5rem;
  }
  .hint {
    color: var(--text-muted);
    font-size: 0.8rem;
  }
  .folder {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
  }
  select,
  input[type="number"] {
    padding: 0.3rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg);
  }
</style>
