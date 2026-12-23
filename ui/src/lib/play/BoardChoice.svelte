<script lang="ts">
  // The board and the colour of a new game, against anybody.
  import type { Color } from "../types";
  import StoneDot from "./StoneDot.svelte";

  type Props = { sizes: number[]; size: number; color: Color };
  let { sizes, size = $bindable(), color = $bindable() }: Props = $props();
</script>

<div class="field">
  <span class="label">Board size</span>
  <div class="segmented" role="group" aria-label="Board size">
    {#each sizes as s (s)}
      <button aria-pressed={size === s} onclick={() => (size = s)}
        >{s}×{s}</button
      >
    {/each}
  </div>
</div>
<div class="field">
  <span class="label">You play</span>
  <div class="segmented" role="group" aria-label="Your colour">
    {#each ["black", "white"] as const as c (c)}
      <button aria-pressed={color === c} onclick={() => (color = c)}
        ><StoneDot color={c} />{c === "black" ? "Black" : "White"}</button
      >
    {/each}
  </div>
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .label {
    font-size: var(--fs-sm);
    font-weight: 500;
    color: var(--text-2);
  }
  .segmented {
    display: flex;
  }
  .segmented button {
    padding: 0 6px;
  }
</style>
