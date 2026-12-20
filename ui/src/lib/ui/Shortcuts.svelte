<script lang="ts">
  // The `?` overlay: every keyboard shortcut of play and review.
  import Icon from "./Icon.svelte";
  import { SHORTCUTS, isHelpKey } from "./shortcuts";

  let { onclose }: { onclose: () => void } = $props();

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape" || isHelpKey(e)) {
      // Marked as handled, so the review does not also close on Escape.
      e.preventDefault();
      e.stopImmediatePropagation();
      onclose();
    }
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<div
  class="backdrop"
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && onclose()}
>
  <div class="dialog" role="dialog" aria-label="Keyboard shortcuts">
    <header>
      <h2>Keyboard shortcuts</h2>
      <button class="icon" onclick={onclose} aria-label="Close"
        ><Icon name="close" size={18} /></button
      >
    </header>
    <div class="body">
      {#each SHORTCUTS as g (g.title)}
        <section>
          <h3>{g.title}</h3>
          <dl>
            {#each g.items as s (s.label)}
              <dt>
                {#each s.keys as k, i (i)}<kbd>{k}</kbd>{/each}
              </dt>
              <dd>{s.label}</dd>
            {/each}
          </dl>
        </section>
      {/each}
      <p class="faint small">On macOS, ⌘ works wherever Ctrl is shown.</p>
    </div>
  </div>
</div>

<style>
  .dialog {
    width: min(480px, 100%);
  }
  .body {
    padding: 0 24px 24px;
    display: flex;
    flex-direction: column;
    gap: 20px;
    overflow: auto;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 16px;
    margin: 0;
  }
  dt {
    display: flex;
    gap: 4px;
  }
  dd {
    margin: 0;
    color: var(--text-2);
  }
  kbd {
    font-family: inherit;
    font-size: var(--fs-xs);
    min-width: 22px;
    padding: 2px 6px;
    text-align: center;
    border: 1px solid var(--line-strong);
    border-bottom-width: 2px;
    border-radius: 4px;
    background: var(--sunken);
    color: var(--text-2);
  }
</style>
