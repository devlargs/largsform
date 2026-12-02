<script lang="ts">
  import { tick } from "svelte";
  import DropZone from "./lib/components/DropZone.svelte";
  import FileList from "./lib/components/FileList.svelte";
  import LiveAnnouncer from "./lib/components/LiveAnnouncer.svelte";
  import NoticeBanner from "./lib/components/NoticeBanner.svelte";
  import OptionsPanel from "./lib/components/OptionsPanel.svelte";
  import TargetPicker from "./lib/components/TargetPicker.svelte";
  import {
    FORMAT_LABELS,
    addFiles,
    cancelItem,
    cancelJob,
    getTargets,
    isCommandError,
    removeFiles,
    startJob,
    type JobEvent,
  } from "./lib/ipc";
  import { store, summaryText } from "./lib/state.svelte";

  let fileList = $state<{ focusOpen: (id: number) => void } | null>(null);
  let cancelButton = $state<HTMLButtonElement | null>(null);
  let convertButton = $state<HTMLButtonElement | null>(null);

  let target = $derived(store.selectedTarget);
  let rowCount = $derived(store.rows.length);

  async function refreshTargets() {
    const ids = store.rows.map((r) => r.file.id);
    store.setTargets(ids.length > 0 ? (await getTargets(ids)).targets : []);
  }

  async function add(paths: string[]) {
    try {
      const result = await addFiles(paths);
      store.addFiles(result.added);
      const messages: string[] = [];
      if (result.added.length > 0) {
        messages.push(
          result.added.length === 1
            ? `Added ${result.added[0]!.name}.`
            : `Added ${result.added.length} files.`,
        );
      }
      for (const r of result.rejected) messages.push(r.error.message);
      if (result.duplicates.length > 0) {
        messages.push(
          `${result.duplicates.length} file${result.duplicates.length === 1 ? " was" : "s were"} already in the list.`,
        );
      }
      rejected = result.rejected.map((r) => r.error.message);
      if (messages.length > 0) store.announce(messages.join(" "));
      await refreshTargets();
    } catch (e) {
      store.announce(isCommandError(e) ? e.message : "Couldn't add those files.");
    }
  }

  let rejected = $state<string[]>([]);

  async function remove(id: number) {
    const row = store.rows.find((r) => r.file.id === id);
    store.removeFile(id);
    await removeFiles([id]);
    if (row) store.announce(`Removed ${row.file.name}.`);
    await refreshTargets();
  }

  async function clearAll() {
    const ids = store.rows.map((r) => r.file.id);
    store.clear();
    rejected = [];
    await removeFiles(ids);
    store.announce("File list cleared.");
  }

  function onEvent(e: JobEvent) {
    store.handleEvent(e);
    if (e.type === "itemFinished" && e.status === "done" && store.rows.length === 1) {
      void tick().then(() => fileList?.focusOpen(e.sourceId));
    }
    if (e.type === "jobFinished") {
      void tick().then(() => {
        if (store.rows.length !== 1 || store.rows[0]?.status !== "done") convertButton?.focus();
      });
    }
  }

  async function convert() {
    if (!store.canConvert || !store.target) return;
    const t = store.selectedTarget;
    const sourceIds = store.rows
      .map((r) => r.file.id)
      .filter((id) => t?.applicableTo.includes(id) || t?.skipped.includes(id));
    store.beginJob();
    store.announce(
      sourceIds.length === 1
        ? `Converting to ${FORMAT_LABELS[store.target]}…`
        : `Converting ${sourceIds.length} files to ${FORMAT_LABELS[store.target]}…`,
    );
    try {
      const { jobId } = await startJob(
        { sourceIds, target: store.target, options: store.jobOptions() },
        onEvent,
      );
      if (store.running) store.jobId = jobId;
      await tick();
      cancelButton?.focus();
    } catch (e) {
      store.running = false;
      for (const r of store.rows) if (r.status === "waiting") r.status = "ready";
      store.announce(isCommandError(e) ? e.message : "The conversion couldn't start.");
    }
  }

  async function cancel() {
    if (store.jobId === null) return;
    store.cancelling = true;
    await cancelJob(store.jobId);
  }

  async function cancelOne(id: number) {
    if (store.jobId !== null) await cancelItem(store.jobId, id);
  }
</script>

<a class="skip-link" href="#main">Skip to content</a>

<header class="app-header">
  <h1>Largsform</h1>
  <p class="tagline">Private, offline image &amp; PDF conversion</p>
</header>

<main id="main" tabindex="-1">
  <DropZone onadd={add} disabled={store.running} />

  {#if rejected.length > 0}
    <ul class="rejected" aria-label="Files that couldn't be added">
      {#each rejected as msg, i (i)}<li>{msg}</li>{/each}
    </ul>
  {/if}

  {#if rowCount > 0}
    <FileList
      bind:this={fileList}
      rows={store.rows}
      busy={store.running}
      onremove={remove}
      oncancel={rowCount > 1 ? cancelOne : undefined}
    />

    <TargetPicker
      targets={store.targets}
      value={store.target}
      total={rowCount}
      disabled={store.running}
      onchange={(f) => (store.target = f)}
    />

    <NoticeBanner {target} total={rowCount} />

    {#if target}
      <OptionsPanel kinds={target.options} bind:options={store.options} disabled={store.running} />
    {/if}

    <div class="bar">
      {#if store.running}
        <button type="button" bind:this={cancelButton} onclick={cancel} disabled={store.cancelling}>
          {store.cancelling ? "Cancelling…" : "Cancel"}
        </button>
      {:else}
        <button
          type="button"
          class="primary"
          bind:this={convertButton}
          onclick={convert}
          disabled={!store.canConvert}
        >
          {store.target ? `Convert to ${FORMAT_LABELS[store.target]}` : "Convert"}
        </button>
        <button type="button" onclick={clearAll}>Clear list</button>
      {/if}
      {#if store.summary && rowCount > 1}
        <p class="summary">{summaryText(store.summary)}</p>
      {/if}
    </div>
  {/if}
</main>

<LiveAnnouncer />

<style>
  .bar {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    margin-top: 1.5rem;
  }
  .summary {
    margin: 0;
    color: var(--text-muted);
  }
  .rejected {
    color: var(--danger);
    margin: 0.75rem 0 0;
    padding-left: 1.2rem;
  }
</style>
