<script lang="ts">
  // Where a game record comes from.
  import Dialog from "../ui/Dialog.svelte";

  type Props = {
    sizes: number[];
    onfile: () => void;
    ontext: (sgf: string) => void;
    onempty: (size: number) => void;
    onclose: () => void;
  };
  let { sizes, onfile, ontext, onempty, onclose }: Props = $props();
  let size = $state(19);
  let pasting = $state(false);
  let text = $state("");
  const focus = (e: HTMLElement) => e.focus();
</script>

<Dialog title="Open" width={400} {onclose}>
  <button class="choice" onclick={onfile}
    ><span>SGF file…<small>Every game in the file is kept.</small></span
    ></button
  >
  {#if pasting}
    <textarea
      rows="5"
      aria-label="SGF text"
      placeholder="Paste the SGF text here (Ctrl V)"
      spellcheck="false"
      bind:value={text}
      use:focus
    ></textarea>
    <button class="primary" disabled={!text.trim()} onclick={() => ontext(text)}
      >Open this text</button
    >
  {:else}
    <button class="choice" onclick={() => (pasting = true)}
      ><span
        >Paste SGF text<small>Copied from a website or another program.</small
        ></span
      ></button
    >
  {/if}
  <div class="empty">
    <button class="choice" onclick={() => onempty(size)}
      ><span>Empty board<small>Set up a position or a problem.</small></span
      ></button
    >
    <select aria-label="Board size" bind:value={size}>
      {#each sizes as s (s)}<option value={s}>{s}×{s}</option>{/each}
    </select>
  </div>
</Dialog>

<style>
  .choice {
    flex: 1;
    height: auto;
    padding: 10px 14px;
    justify-content: flex-start;
    text-align: left;
    white-space: normal;
  }
  small {
    display: block;
    font-weight: 400;
    font-size: var(--fs-sm);
    color: var(--text-3);
  }
  textarea {
    font-family: ui-monospace, monospace;
    font-size: var(--fs-sm);
    padding: 10px 12px;
    resize: none;
    color: var(--text);
    background: var(--sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
  .empty {
    display: flex;
    gap: 8px;
  }
  select {
    height: auto;
  }
</style>
