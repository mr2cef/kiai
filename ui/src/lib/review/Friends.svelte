<script lang="ts">
  // The strip of a shared review: who is here and what happened last.
  import type { NodeView, SharedView } from "../types";
  import { doing, lastAction } from "./together";

  type Props = {
    shared: SharedView;
    node: NodeView;
    onalone: (on: boolean, share: boolean) => void;
    /** Takes the strip away after the review has ended. */
    onleave: () => void;
  };
  let { shared, node, onalone, onleave }: Props = $props();
</script>

<div class="strip" class:alone={shared.alone}>
  <div class="top">
    {#if shared.connected}
      <div class="people">
        {#each shared.people as p (p.id)}
          <span
            class="person small"
            class:away={p.away}
            title={doing(shared, p.id)}
            ><i></i>{p.name}{p.id === shared.me ? " (you)" : ""}</span
          >
        {/each}
      </div>
      {#if !shared.alone}
        <button
          class="mini"
          onclick={() => onalone(true, false)}
          title="Try something only you see. The others go on."
          >Try alone</button
        >
      {/if}
    {/if}
  </div>
  <p class="faint small" aria-live="polite">{lastAction(shared, node)}</p>
  {#if !shared.connected}
    <button class="mini" onclick={onleave}>Go on alone</button>
  {:else if shared.alone}
    <div class="top">
      <button class="mini" onclick={() => onalone(false, false)}
        >Back to the others</button
      >
      <button
        class="quiet mini"
        onclick={() => onalone(false, true)}
        title="Adds what you tried to the shared review">Show everyone</button
      >
    </div>
  {/if}
</div>

<style>
  .strip {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 8px 12px;
    background: var(--sunken);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .strip.alone {
    border-color: var(--accent);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
  }
  .top:empty {
    display: none;
  }
  .people {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
  }
  .person {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .person i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
  }
  .person.away {
    color: var(--text-3);
  }
  .person.away i {
    background: none;
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
</style>
