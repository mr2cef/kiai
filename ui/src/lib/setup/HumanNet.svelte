<script lang="ts">
  // Download of KataGo's human net, the extra for human-like opponents
  // (ADR 0009). Shown in the new-game form and under Settings → Engine.
  import { api } from "../api";
  import type { HumanNet, ModelsInfo } from "../types";
  import Icon from "../ui/Icon.svelte";
  import { download } from "./download.svelte";
  import DownloadProgress from "./DownloadProgress.svelte";

  type Props = {
    net: HumanNet;
    /** The net was downloaded or removed; KataGo restarts. */
    onchange: (m: ModelsInfo) => void;
  };
  let { net, onchange }: Props = $props();

  let error = $state<string | null>(null);
  let confirmRemove = $state(false);

  async function get() {
    error = null;
    try {
      const m = await download.run(net.id);
      if (m) onchange(m);
    } catch (e) {
      error = String(e);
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
        : "Human-like opponents and past pros need this extra net, trained on games between people. KataGo loads it with the first such game."}</small
    >
    {#if error}<small class="error">{error}</small>{/if}
  </span>
  {#if download.id === net.id}
    <DownloadProgress />
  {:else if !net.installed}
    <button
      onclick={get}
      disabled={!!download.id}
      aria-label={`Download, ${net.sizeMb} MB`}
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
</style>
