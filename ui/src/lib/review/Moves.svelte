<script lang="ts">
  // Moving through the game and ordering its variations.
  import Icon from "../ui/Icon.svelte";
  import type { ReviewState } from "../types";
  import { branch, type Stop } from "./nav";
  import Tree from "./Tree.svelte";

  type Props = {
    review: ReviewState;
    stop: Stop;
    ongoto: (id: number) => void;
    onstep: (dir: 1 | -1) => void;
    onstop: (dir: 1 | -1) => void;
    /** Asks for a move number. */
    onnumber: () => void;
    onpromote: () => void;
    onup: (node: number, index: number) => void;
    oncopy: () => void;
    canPaste: boolean;
    onpaste: () => void;
    ondelete: () => void;
  };
  let {
    review,
    stop = $bindable(),
    ongoto,
    onstep,
    onstop,
    onnumber,
    onpromote,
    onup,
    oncopy,
    canPaste,
    onpaste,
    ondelete,
  }: Props = $props();

  let own = $derived(branch(review.nodes, review.cursor));
  let onMain = $derived(review.mainLine.includes(review.cursor));
</script>

<section class="part">
  <div class="part-head"><h3>Moves and variations</h3></div>
  <div class="nav">
    <button
      class="icon"
      onclick={() => onstep(-1)}
      aria-label="Back"
      title="Back (←)"><Icon name="prev" /></button
    >
    <button class="quiet number num" onclick={onnumber} title="Go to a move…"
      >Move {review.nodes[review.cursor].moveNumber}</button
    >
    <button
      class="icon"
      onclick={() => onstep(1)}
      aria-label="Forward"
      title="Forward (→)"><Icon name="next" /></button
    >
    <span class="spacer"></span>
    <select aria-label="Jump to the next" bind:value={stop}>
      <option value="mistake">Mistake</option>
      <option value="comment">Comment</option>
      <option value="variation">Variation</option>
    </select>
    <button
      class="icon"
      onclick={() => onstop(-1)}
      aria-label="Previous {stop}"
      title="Previous {stop} (↑)"><Icon name="prev" /></button
    >
    <button
      class="icon"
      onclick={() => onstop(1)}
      aria-label="Next {stop}"
      title="Next {stop} (↓)"><Icon name="next" /></button
    >
  </div>
  <Tree nodes={review.nodes} cursor={review.cursor} {ongoto} />
  <div class="order">
    <button
      class="quiet mini"
      onclick={onpromote}
      disabled={onMain}
      title={onMain ? "This is the main line" : "Make this the main line"}
      >Main line</button
    >
    <button
      class="quiet mini"
      onclick={() => own && onup(own.node, own.index - 1)}
      disabled={!own || own.index === 0}
      title={own?.index
        ? "Move this variation up"
        : "There is no variation above"}>Move up</button
    >
    <button
      class="quiet mini"
      onclick={oncopy}
      title="Copy everything from here as SGF">Copy</button
    >
    <button
      class="quiet mini"
      onclick={onpaste}
      disabled={!canPaste}
      title={canPaste
        ? "Add the copied moves after this one"
        : "Copy moves first. Ctrl V adds SGF text from other programs"}
      >Paste</button
    >
    <button
      class="quiet mini"
      onclick={ondelete}
      disabled={review.cursor === 0}
      title={review.cursor === 0
        ? "The start cannot be deleted"
        : "Delete everything from here"}>Delete</button
    >
  </div>
</section>

<style>
  .nav {
    display: flex;
    align-items: center;
    gap: 2px;
    margin: 0 -8px;
  }
  .number {
    min-width: 5.2rem;
    padding: 0 4px;
    color: var(--text);
  }
  .spacer {
    flex: 1;
  }
  select {
    height: 32px;
    padding-left: 4px;
    font-size: var(--fs-sm);
    color: var(--text-2);
    background-color: transparent;
    border-color: transparent;
  }
  .order {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 4px;
  }
</style>
