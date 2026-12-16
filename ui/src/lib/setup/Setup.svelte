<script lang="ts">
  // First-start wizard (WP 2.8): pick the KataGo backend and, if no neural
  // net is installed, download it. Also reachable later via "⚙ Engine".
  import { onMount } from "svelte";
  import { api, onDownloadProgress } from "../api";
  import type { Backend, EngineInfo, SetupInfo } from "../types";
  import { formatMb, percent } from "./progress";
  import Icon from "../ui/Icon.svelte";
  import Logo from "../ui/Logo.svelte";

  type Props = {
    info: SetupInfo;
    engine: EngineInfo | null;
    /** Called after the choice was saved and the engine restarts. */
    ondone: () => void;
    /** `null` while the wizard must be completed (first start, no model). */
    onclose: (() => void) | null;
  };
  let { info, engine, ondone, onclose }: Props = $props();

  // Start from the saved choice; the user may then change it here.
  // svelte-ignore state_referenced_locally
  let backend = $state<Backend>(info.backend);
  // svelte-ignore state_referenced_locally
  let modelInstalled = $state(info.modelInstalled);
  let downloading = $state(false);
  let received = $state(0);
  let total = $state<number | null>(null);
  let error = $state<string | null>(null);

  const BACKENDS: { id: Backend; label: string; hint: string }[] = [
    {
      id: "gpu",
      label: "Graphics card",
      hint: "Recommended. Fast; needs an OpenCL-capable driver.",
    },
    {
      id: "cpu",
      label: "Processor",
      hint: "Works everywhere, but several times slower. Use fewer visits.",
    },
  ];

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

  async function start() {
    error = null;
    try {
      await api.applyEngineSettings({ backend });
      ondone();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="backdrop" role="presentation">
  <div class="dialog panel" role="dialog" aria-label="Set up KataGo">
    <header>
      <span class="logo"><Logo size={30} /></span>
      <div>
        <span class="eyebrow">Engine</span>
        <h2>Set up KataGo</h2>
      </div>
      {#if onclose}
        <button class="icon" onclick={onclose} aria-label="Close"
          ><Icon name="close" size={18} /></button
        >
      {/if}
    </header>
    <p class="lead">
      Kiai plays and rates your moves with KataGo, a strong open-source Go AI.
      It runs entirely on this computer.
    </p>

    {#if engine?.status === "error" && engine.message}
      <p class="notice">
        {engine.message}
        {#if engine.backend === "gpu" && info.backends.includes("cpu")}
          <br />If your graphics card is not supported, choose “Processor”.
        {/if}
      </p>
    {/if}

    <section>
      <h3><span class="step">1</span> How should KataGo compute?</h3>
      <div class="choices">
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
            <strong>{b.label}</strong>
            <small
              >{available
                ? b.hint
                : "Not included in this installation."}</small
            >
          </label>
        {/each}
      </div>
    </section>

    <section>
      <h3><span class="step">2</span> Neural network</h3>
      {#if modelInstalled}
        <p class="ok">Installed.</p>
      {:else}
        <p class="muted">
          About 100 MB, downloaded once from katagotraining.org and checked
          against a pinned checksum.
        </p>
        {#if downloading}
          <progress value={received} max={total ?? undefined}></progress>
          <p class="faint num small">
            {formatMb(received)}{total ? ` of ${formatMb(total)}` : ""}
            {total ? `· ${percent(received, total)} %` : ""}
          </p>
        {:else}
          <button onclick={download}>
            <Icon name="save" size={15} /> Download
          </button>
        {/if}
      {/if}
    </section>

    {#if error}<p class="notice">{error}</p>{/if}

    <footer>
      <button
        class="primary"
        onclick={start}
        disabled={!modelInstalled || downloading}>Start KataGo</button
      >
    </footer>
  </div>
</div>

<style>
  .panel {
    width: min(560px, 94vw);
    padding: 1.6rem 1.8rem 1.4rem;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.9rem;
  }
  header > div {
    flex: 1;
  }
  .logo {
    color: var(--gold);
  }
  h2 {
    font-size: 1.8rem;
    line-height: 1.1;
  }
  .lead {
    margin: 1rem 0 0.4rem;
    color: var(--paper-2);
  }
  section {
    padding: 1.1rem 0 0.2rem;
  }
  h3 {
    font-size: 1.2rem;
    margin-bottom: 0.7rem;
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .step {
    display: inline-grid;
    place-items: center;
    width: 1.5rem;
    height: 1.5rem;
    border-radius: 50%;
    border: 1px solid var(--gold);
    color: var(--gold-2);
    font-family: var(--sans);
    font-size: 11px;
    font-weight: 600;
  }
  .choices {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.6rem;
  }
  .choice {
    display: grid;
    gap: 0.2rem;
    padding: 0.8rem 0.9rem;
    border-radius: var(--radius);
    border: 1px solid var(--line-2);
    background: var(--ink-1);
    cursor: pointer;
    transition:
      border-color 0.2s,
      background 0.2s;
  }
  .choice input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .choice.on {
    border-color: var(--gold);
    background: var(--gold-soft);
  }
  .choice.off {
    opacity: 0.45;
    cursor: default;
  }
  .choice small {
    color: var(--paper-3);
    font-size: 12px;
    line-height: 1.4;
  }
  .ok {
    color: #86c79a;
    margin: 0;
  }
  p {
    margin: 0 0 0.7rem;
  }
  .small {
    font-size: 12px;
    margin-top: 0.4rem;
  }
  .notice {
    margin: 0.8rem 0 0;
    padding: 0.6rem 0.8rem;
    border-radius: var(--radius-sm);
    border: 1px solid rgba(208, 80, 63, 0.35);
    color: #ecc4bb;
    font-size: 12.5px;
    white-space: pre-wrap;
  }
  section button {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    margin-top: 1.4rem;
  }
  footer .primary {
    padding: 0.6rem 1.4rem;
  }
</style>
