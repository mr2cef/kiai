<script lang="ts">
  // Download of KataGo's human net, the extra for human-like opponents
  // (ADR 0009). Shown in the new-game form and under Settings → Engine.
  import { onMount } from "svelte";
  import { api, onDownloadProgress } from "../api";
  import type { HumanNet, ModelsInfo } from "../types";
  import Icon from "../ui/Icon.svelte";
  import { percent } from "./progress";

  type Props = {
    net: HumanNet;
    /** The net was downloaded or removed; KataGo restarts. */
    onchange: (m: ModelsInfo) => void;
  };
  let { net, onchange }: Props = $props();

  let downloading = $state(false);
  let received = $state(0);
  let total = $state<number | null>(null);
  let error = $state<string | null>(null);
  let confirmRemove = $state(false);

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
    total = null;
    try {
      onchange(await api.downloadModel(net.id));
    } catch (e) {
      if (!String(e).includes("cancelled")) error = String(e);
    } finally {
      downloading = false;
    }
  }

  async function remove() {
    confirmRemove = false;
    error = null;
    try {
      onchange(await api.removeModel(net.file));
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="human">
  <span class="text">
    <strong>Human net</strong>
    <small
      >{net.installed
        ? "For human-like opponents and past pros."
        : "Human-like opponents and past pros need this extra net, trained on games between people. It runs on the processor, also when KataGo uses the graphics card."}</small
    >
    {#if error}<small class="error">{error}</small>{/if}
  </span>
  {#if downloading}
    <progress value={received} max={total ?? undefined}></progress>
    <small class="num">{total ? `${percent(received, total)} %` : "…"}</small>
    <button class="quiet" onclick={() => api.cancelDownload()}>Cancel</button>
  {:else if !net.installed}
    <button onclick={download} aria-label={`Download, ${net.sizeMb} MB`}
      ><Icon name="download" size={14} />
      <span class="num">{net.sizeMb} MB</span></button
    >
  {:else if confirmRemove}
    <button onclick={remove}>Remove</button>
    <button class="quiet" onclick={() => (confirmRemove = false)}>Keep</button>
  {:else if net.removable}
    <button
      class="icon"
      onclick={() => (confirmRemove = true)}
      aria-label="Remove the human net"
      title="Remove from this computer"><Icon name="trash" size={16} /></button
    >
  {/if}
</div>

<style>
  .human {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 10px 12px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
  .text {
    flex: 1 1 180px;
    display: flex;
    flex-direction: column;
  }
  small {
    color: var(--text-3);
    font-size: var(--fs-sm);
  }
  .error {
    color: var(--danger);
  }
  progress {
    flex: 1 1 80px;
    width: auto;
  }
</style>
