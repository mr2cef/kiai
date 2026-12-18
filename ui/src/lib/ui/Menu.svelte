<script module lang="ts">
  export type MenuItem =
    | { label: string; keys?: string; disabled?: boolean; run: () => void }
    | "separator";
</script>

<script lang="ts">
  // The app menu (☰): game actions, then settings. Closes on choice,
  // Escape or a click outside.
  import Icon from "./Icon.svelte";

  let { items }: { items: MenuItem[] } = $props();
  let open = $state(false);
  let root: HTMLElement;

  function choose(run: () => void) {
    open = false;
    run();
  }

  function outside(e: PointerEvent) {
    if (open && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window
  onpointerdown={outside}
  onkeydown={(e) => e.key === "Escape" && (open = false)}
/>

<div class="menu" bind:this={root}>
  <button
    class="icon"
    aria-label="Menu"
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => (open = !open)}><Icon name="menu" size={18} /></button
  >
  {#if open}
    <div class="popup" role="menu">
      {#each items as item, i (i)}
        {#if item === "separator"}
          <hr />
        {:else}
          <button
            role="menuitem"
            disabled={item.disabled}
            onclick={() => choose(item.run)}
          >
            <span>{item.label}</span>
            {#if item.keys}<kbd>{item.keys}</kbd>{/if}
          </button>
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .menu {
    position: relative;
  }
  .popup {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 40;
    min-width: 230px;
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    box-shadow: 0 16px 40px -12px rgb(0 0 0 / 0.45);
    display: flex;
    flex-direction: column;
    animation: rise 0.12s var(--ease);
  }
  .popup button {
    justify-content: space-between;
    background: transparent;
    border-color: transparent;
    height: 34px;
    padding: 0 10px;
  }
  .popup button:hover:not(:disabled) {
    background: var(--raised);
    border-color: transparent;
  }
  kbd {
    font-family: inherit;
    font-size: var(--fs-xs);
    color: var(--text-3);
  }
  hr {
    border: none;
    border-top: 1px solid var(--line);
    margin: 6px 4px;
  }
</style>
