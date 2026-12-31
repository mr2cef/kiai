<script lang="ts">
  // Finds words in the comments and names of all positions.
  import Dialog from "../ui/Dialog.svelte";
  import type { NodeView } from "../types";
  import { search } from "./nav";

  type Props = {
    nodes: NodeView[];
    ongo: (node: number) => void;
    onclose: () => void;
  };
  let { nodes, ongo, onclose }: Props = $props();
  let words = $state("");
  let found = $derived(search(nodes, words));
  const focus = (e: HTMLInputElement) => e.focus();
</script>

<Dialog title="Find" width={420} {onclose}>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      if (found.length) ongo(found[0].id);
    }}
  >
    <input
      type="text"
      aria-label="Words to find"
      placeholder="Words in comments and names"
      bind:value={words}
      use:focus
    />
  </form>
  {#if words.trim()}
    <ul>
      {#each found as f (f.id)}
        <li>
          <button class="quiet" onclick={() => ongo(f.id)}
            ><span class="num">{f.moveNumber || "Start"}</span>
            <span class="text">{f.text}</span></button
          >
        </li>
      {:else}
        <li class="faint small">Nothing found.</li>
      {/each}
    </ul>
  {/if}
</Dialog>

<style>
  input {
    width: 100%;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    max-height: 320px;
    overflow: auto;
  }
  button {
    width: 100%;
    justify-content: flex-start;
    gap: 12px;
  }
  .num {
    flex: none;
    min-width: 2.6rem;
    text-align: right;
    color: var(--text-3);
  }
  .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
