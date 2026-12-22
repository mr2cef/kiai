<script lang="ts">
  // KataGo setup: backend and neural net (WP 2.8, ADR 0008). Shown by the
  // first-start wizard and under Settings → Engine.
  import { onMount } from "svelte";
  import { api, onDownloadProgress, pickNetFile } from "../api";
  import type { Backend, EngineInfo, ModelsInfo, SetupInfo } from "../types";
  import Icon from "../ui/Icon.svelte";
  import HumanNet from "./HumanNet.svelte";
  import { initialNet, modelChoice, netRows } from "./nets";
  import { formatMb, percent } from "./progress";

  type Props = {
    info: SetupInfo;
    engine: EngineInfo | null;
    /** Called after the choice was saved and the engine restarts. */
    ondone: () => void;
  };
  let { info, engine, ondone }: Props = $props();

  // svelte-ignore state_referenced_locally
  let backend = $state<Backend>(info.backend);
  // svelte-ignore state_referenced_locally
  let models = $state<ModelsInfo>(info.models);
  // svelte-ignore state_referenced_locally
  let selected = $state<string | null>(initialNet(info.models, info.backend));
  /** The user picked a net; until then the selection follows the backend. */
  let picked = $state(false);
  /** Catalog id being downloaded. */
  let downloading = $state<string | null>(null);
  let received = $state(0);
  let total = $state<number | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  /** File whose remove button was pressed: asks once more. */
  let confirmRemove = $state<string | null>(null);

  const BACKENDS: { id: Backend; label: string; hint: string }[] = [
    {
      id: "gpu",
      label: "Graphics card",
      hint: "Fast. Needs an OpenCL driver.",
    },
    {
      id: "cpu",
      label: "Processor",
      hint: "Works everywhere, several times slower.",
    },
  ];

  let rows = $derived(netRows(models, backend));
  let current = $derived(rows.find((r) => r.file === selected) ?? null);
  let wizard = $derived(info.firstStart || engine?.status === "setup");
  let changed = $derived(
    backend !== info.backend || selected !== info.models.active,
  );
  let canApply = $derived(!!current?.installed && !downloading && !busy);

  /** Nothing installed yet: offer the net that suits the backend. */
  function chooseBackend(b: Backend) {
    backend = b;
    if (!picked && !models.active) selected = initialNet(models, b);
  }

  function choose(file: string) {
    selected = file;
    picked = true;
  }

  onMount(() => {
    const un = onDownloadProgress((p) => {
      received = p.received;
      total = p.total;
    });
    return () => void un.then((f) => f());
  });

  async function download(id: string, file: string) {
    choose(file);
    downloading = id;
    error = null;
    received = 0;
    total = null;
    try {
      models = await api.downloadModel(id);
    } catch (e) {
      if (!String(e).includes("cancelled")) error = String(e);
    } finally {
      downloading = null;
    }
  }

  async function addFile() {
    error = null;
    const path = await pickNetFile();
    if (!path) return;
    try {
      models = await api.addModel(path);
      choose(path.split(/[\\/]/).pop() ?? path);
    } catch (e) {
      error = String(e);
    }
  }

  async function remove(file: string) {
    confirmRemove = null;
    error = null;
    try {
      models = await api.removeModel(file);
      if (selected === file) selected = initialNet(models, backend);
    } catch (e) {
      error = String(e);
    }
  }

  function humanChanged(m: ModelsInfo) {
    models = m;
    ondone(); // the new-game form offers the opponents
  }

  async function apply() {
    error = null;
    busy = true;
    try {
      await api.applyEngineSettings({
        backend,
        model: modelChoice(models, selected),
      });
      ondone();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="engine">
  {#if !wizard && current?.installed && (changed || engine?.status === "error")}
    <div class="restart" role="status">
      <span
        >{changed
          ? "Restart KataGo to use this."
          : "KataGo is not running."}</span
      >
      <button class="primary" onclick={apply} disabled={!canApply}
        >Restart</button
      >
    </div>
  {/if}
  {#if engine?.status === "error" && engine.message}
    <p class="notice">
      {engine.message}
      {#if engine.backend === "gpu" && info.backends.includes("cpu")}
        If your graphics card is not supported, choose Processor.
      {/if}
      {#if current?.catalogId !== "b10"}
        A lighter net also helps on slow computers.
      {/if}
    </p>
  {/if}

  <section>
    <h3>Computes on</h3>
    <div class="choices" role="radiogroup" aria-label="Backend">
      {#each BACKENDS as b (b.id)}
        {@const available = info.backends.includes(b.id)}
        <label
          class="choice"
          class:on={backend === b.id}
          class:off={!available}
        >
          <input
            type="radio"
            name="backend"
            value={b.id}
            checked={backend === b.id}
            onchange={() => chooseBackend(b.id)}
            disabled={!available}
          />
          <span>
            <strong>{b.label}</strong>
            <small>{available ? b.hint : "Not in this installation."}</small>
          </span>
        </label>
      {/each}
    </div>
  </section>

  <section>
    <h3>Neural network</h3>
    <p class="muted small">
      Bigger nets play stronger but think slower. Kiai rates your moves with the
      same net, so a light one also gives faster feedback.
    </p>
    {#if models.envOverride}
      <p class="notice">
        KIAI_KATAGO_MODEL is set, so KataGo uses that file whatever you choose
        here.
      </p>
    {/if}
    <div class="nets" role="radiogroup" aria-label="Neural network">
      {#each rows as r (r.file)}
        {@const isDownloading = downloading === r.catalogId && !!r.catalogId}
        <div class="net" class:on={selected === r.file}>
          <label>
            <input
              type="radio"
              name="net"
              value={r.file}
              checked={selected === r.file}
              onchange={() => choose(r.file)}
            />
            <span class="text">
              <span class="title">
                <strong>{r.label}</strong>
                {#if r.recommended}<span class="tag">Recommended</span>{/if}
                {#if engine?.status === "ready" && engine.model === r.file}
                  <span class="tag running">In use</span>
                {/if}
              </span>
              <small>{r.hint}</small>
            </span>
          </label>
          <span class="state">
            {#if isDownloading}
              <span class="progress">
                <progress value={received} max={total ?? undefined}></progress>
                <small class="num"
                  >{total
                    ? `${percent(received, total)} %`
                    : formatMb(received)}</small
                >
              </span>
              <button class="quiet" onclick={() => api.cancelDownload()}
                >Cancel</button
              >
            {:else if !r.installed && r.catalogId}
              <button
                onclick={() => download(r.catalogId!, r.file)}
                disabled={!!downloading}
                aria-label={`Download ${r.label}, ${r.sizeMb} MB`}
                ><Icon name="download" size={14} />
                <span class="num">{r.sizeMb} MB</span></button
              >
            {:else if r.removable && confirmRemove === r.file}
              <small>Remove?</small>
              <button onclick={() => remove(r.file)}>Remove</button>
              <button class="quiet" onclick={() => (confirmRemove = null)}
                >Keep</button
              >
            {:else if r.removable}
              <button
                class="icon"
                onclick={() => (confirmRemove = r.file)}
                disabled={!!downloading}
                aria-label={`Remove ${r.label}`}
                title="Remove from this computer"
                ><Icon name="trash" size={16} /></button
              >
            {/if}
          </span>
        </div>
      {/each}
    </div>
    <div class="add">
      <button class="quiet" onclick={addFile} disabled={!!downloading}
        ><Icon name="plus" size={14} /> Add a net file…</button
      >
      <small class="faint"
        >Any KataGo net (.bin.gz), e.g. from katagotraining.org/networks.
        Downloads above are checked against a pinned checksum.</small
      >
    </div>
  </section>

  {#if !info.firstStart}
    <section>
      <h3>Extras</h3>
      <HumanNet net={models.human} onchange={humanChanged} />
    </section>
  {/if}

  {#if error}<p class="notice">{error}</p>{/if}

  {#if wizard}
    <div class="actions">
      {#if current && !current.installed && !downloading}
        <span class="faint small">Download the net first.</span>
      {/if}
      <button class="primary" onclick={apply} disabled={!canApply}
        >Start KataGo</button
      >
    </div>
  {/if}
</div>

<style>
  .engine {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .choices {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .choice,
  .net {
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
  .choice {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 12px;
    cursor: pointer;
  }
  .choice.on,
  .net.on {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .choice.off {
    opacity: 0.5;
    cursor: default;
  }
  input[type="radio"] {
    accent-color: var(--accent);
    margin: 3px 0 0;
  }
  .choice span,
  .text {
    display: flex;
    flex-direction: column;
  }
  small {
    color: var(--text-3);
    font-size: var(--fs-sm);
  }
  .nets {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .net {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
  }
  .net label {
    flex: 1;
    display: flex;
    gap: 10px;
    align-items: flex-start;
    cursor: pointer;
    min-width: 0;
  }
  .text small {
    overflow-wrap: anywhere;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .tag {
    font-size: var(--fs-xs);
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid var(--accent);
    color: var(--accent);
  }
  .tag.running {
    border-color: var(--line-strong);
    color: var(--text-2);
  }
  .state {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }
  .state button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .progress {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
  }
  .progress progress {
    width: 96px;
  }
  .add {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }
  .add button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .notice {
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--sunken);
    border: 1px solid var(--line-strong);
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .restart {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 8px 8px 14px;
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    background: var(--raised);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 12px;
  }
</style>
