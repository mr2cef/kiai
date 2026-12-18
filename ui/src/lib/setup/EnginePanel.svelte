<script lang="ts">
  // KataGo setup (WP 2.8): backend and neural network. Shown by the
  // first-start wizard and under Settings → Engine.
  import { onMount } from "svelte";
  import { api, onDownloadProgress } from "../api";
  import type { Backend, EngineInfo, SetupInfo } from "../types";
  import { formatMb, percent } from "./progress";

  type Props = {
    info: SetupInfo;
    engine: EngineInfo | null;
    /** Called after the choice was saved and the engine restarts. */
    ondone: () => void;
    /** Label of the apply button. */
    action?: string;
  };
  let { info, engine, ondone, action = "Start KataGo" }: Props = $props();

  // svelte-ignore state_referenced_locally
  let backend = $state<Backend>(info.backend);
  // svelte-ignore state_referenced_locally
  let modelInstalled = $state(info.modelInstalled);
  let downloading = $state(false);
  let received = $state(0);
  let total = $state<number | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);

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

  let changed = $derived(
    backend !== info.backend ||
      !info.modelInstalled ||
      info.firstStart ||
      engine?.status !== "ready",
  );

  onMount(() => {
    const un = onDownloadProgress((p) => {
      received = p.received;
      total = p.total;
    });
    return () => void un.then((f) => f());
  });

  async function download() {
    downloading = true;
    error = null;
    received = 0;
    try {
      await api.downloadModel();
      modelInstalled = true;
    } catch (e) {
      error = String(e);
    } finally {
      downloading = false;
    }
  }

  async function apply() {
    error = null;
    busy = true;
    try {
      await api.applyEngineSettings({ backend });
      ondone();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="engine">
  {#if engine?.status === "error" && engine.message}
    <p class="notice">
      {engine.message}
      {#if engine.backend === "gpu" && info.backends.includes("cpu")}
        If your graphics card is not supported, choose Processor.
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
            bind:group={backend}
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
    {#if modelInstalled}
      <p class="muted">Installed.</p>
    {:else}
      <p class="muted">
        About 100 MB, downloaded once from katagotraining.org and checked
        against a pinned checksum.
      </p>
      {#if downloading}
        <progress value={received} max={total ?? undefined}></progress>
        <p class="faint small num">
          {formatMb(received)}{total ? ` of ${formatMb(total)}` : ""}
          {total ? `· ${percent(received, total)} %` : ""}
        </p>
      {:else}
        <button onclick={download}>Download</button>
      {/if}
    {/if}
  </section>

  {#if error}<p class="notice">{error}</p>{/if}

  <div class="actions">
    <button
      class="primary"
      onclick={apply}
      disabled={!modelInstalled || downloading || busy || !changed}
      >{action}</button
    >
  </div>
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
  .choice {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 12px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  .choice.on {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .choice.off {
    opacity: 0.5;
    cursor: default;
  }
  .choice input {
    accent-color: var(--accent);
    margin: 3px 0 0;
  }
  .choice span {
    display: flex;
    flex-direction: column;
  }
  .choice small {
    color: var(--text-3);
    font-size: var(--fs-sm);
  }
  .notice {
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--sunken);
    border: 1px solid var(--line-strong);
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
  }
</style>
