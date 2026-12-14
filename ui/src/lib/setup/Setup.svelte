<script lang="ts">
  // First-start wizard (WP 2.8): pick the KataGo backend and, if no neural
  // net is installed, download it. Also reachable later via "⚙ Engine".
  import { onMount } from "svelte";
  import { api, onDownloadProgress } from "../api";
  import type { Backend, EngineInfo, SetupInfo } from "../types";
  import { formatMb, percent } from "./progress";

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
      label: "Graphics card (recommended)",
      hint: "Fast. Needs an OpenCL-capable GPU driver.",
    },
    {
      id: "cpu",
      label: "Processor only",
      hint: "Works on every computer, but thinks several times slower. Use fewer visits.",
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
  <div class="panel" role="dialog" aria-label="Set up KataGo">
    <header>
      <h2>Set up KataGo</h2>
      {#if onclose}
        <button class="x" onclick={onclose} aria-label="Close">✕</button>
      {/if}
    </header>
    <p class="muted">
      Kiai uses KataGo, a strong open-source Go AI, to play against you and to
      rate your moves. It runs entirely on this computer.
    </p>

    {#if engine?.status === "error" && engine.message}
      <p class="notice bad">
        {engine.message}
        {#if engine.backend === "gpu" && info.backends.includes("cpu")}
          <br />If your graphics card is not supported, choose "Processor only".
        {/if}
      </p>
    {/if}

    <h3>1. How should KataGo compute?</h3>
    {#each BACKENDS as b (b.id)}
      {@const available = info.backends.includes(b.id)}
      <label class="choice" class:off={!available}>
        <input
          type="radio"
          name="backend"
          value={b.id}
          bind:group={backend}
          disabled={!available}
        />
        <span>
          <strong>{b.label}</strong>
          <small
            >{available ? b.hint : "Not included in this installation."}</small
          >
        </span>
      </label>
    {/each}

    <h3>2. Neural network</h3>
    {#if modelInstalled}
      <p>✓ Installed.</p>
    {:else}
      <p>
        KataGo needs its neural network (about 100 MB, downloaded once from
        katagotraining.org and checked against a pinned checksum).
      </p>
      {#if downloading}
        <progress value={received} max={total ?? undefined}></progress>
        <p class="muted">
          {formatMb(received)}{total ? ` of ${formatMb(total)}` : ""}
          {total ? `(${percent(received, total)} %)` : ""}
        </p>
      {:else}
        <button onclick={download}>Download</button>
      {/if}
    {/if}

    {#if error}<p class="notice bad">{error}</p>{/if}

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
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.55);
    display: grid;
    place-items: center;
    z-index: 20;
  }
  .panel {
    background: #26221e;
    border: 1px solid #3a342d;
    border-radius: 10px;
    width: min(560px, 95vw);
    max-height: 92vh;
    overflow-y: auto;
    padding: 1rem 1.2rem;
  }
  header,
  footer {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  footer {
    justify-content: flex-end;
    margin-top: 1rem;
  }
  h2 {
    margin: 0;
    flex: 1;
  }
  h3 {
    font-size: 0.95rem;
    margin: 1.1rem 0 0.4rem;
    color: #d9a441;
  }
  .choice {
    display: flex;
    gap: 0.6rem;
    align-items: flex-start;
    padding: 0.4rem 0;
  }
  .choice span {
    display: grid;
  }
  .choice.off {
    opacity: 0.5;
  }
  small,
  .muted {
    color: #a59c90;
  }
  progress {
    width: 100%;
  }
  .notice.bad {
    color: #f0a39a;
    white-space: pre-wrap;
  }
</style>
