<script lang="ts">
  // Every dialog: closes with ✕, Escape and a click outside, keeps the
  // keyboard focus inside and gives it back afterwards. A long body scrolls;
  // the header and the footer stay in view.
  import { onMount, type Snippet } from "svelte";
  import Icon from "./Icon.svelte";
  import { nextFocus } from "./focus";

  type Props = {
    title: string;
    width?: number;
    /** Missing: the dialog cannot be dismissed (first-start wizard). */
    onclose?: () => void;
    /** Draws its own header and body (Settings). */
    bare?: boolean;
    children: Snippet;
    /** Main action, always visible below the scrolling body. */
    footer?: Snippet;
  };
  let {
    title,
    width = 460,
    onclose,
    bare = false,
    children,
    footer,
  }: Props = $props();

  let dialog: HTMLElement;

  const FOCUSABLE =
    'button, input, select, textarea, summary, a[href], [tabindex="0"]';
  const focusable = () =>
    [...dialog.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
      (e) => !e.matches(":disabled") && e.offsetParent !== null,
    );

  // Asked before the content is there, which may take the focus itself.
  const before = document.activeElement as HTMLElement | null;

  onMount(() => {
    if (!dialog.contains(document.activeElement)) dialog.focus();
    return () => {
      if (before?.isConnected) before.focus();
    };
  });

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape" && onclose) {
      // Handled here: nothing under the dialog may react as well.
      e.preventDefault();
      e.stopImmediatePropagation();
      onclose();
    } else if (e.key === "Tab") {
      const items = focusable();
      const at = items.indexOf(document.activeElement as HTMLElement);
      const next = nextFocus(items.length, at, e.shiftKey);
      if (next !== null) {
        e.preventDefault();
        (items[next] ?? dialog).focus();
      }
    }
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<div
  class="backdrop"
  role="presentation"
  onpointerdown={(e) => e.target === e.currentTarget && onclose?.()}
>
  <div
    class="dialog"
    class:bare
    style:--w={`${width}px`}
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    bind:this={dialog}
  >
    {#if bare}
      {@render children()}
    {:else}
      <header>
        <h2>{title}</h2>
        {#if onclose}
          <button
            class="icon"
            onclick={onclose}
            aria-label="Close"
            title="Close (Esc)"><Icon name="close" size={18} /></button
          >
        {/if}
      </header>
      <div class="body">{@render children()}</div>
      {#if footer}<footer>{@render footer()}</footer>{/if}
    {/if}
  </div>
</div>

<style>
  .dialog {
    width: min(var(--w), 100%);
    outline: none;
  }
  .dialog.bare {
    flex-direction: row;
    overflow: hidden;
    height: min(680px, calc(100vh - 48px));
  }
  header,
  footer {
    flex: none;
  }
  .body {
    /* Shrinks below its content, so it scrolls instead of growing out. */
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    padding: 4px 24px 24px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .body > :global(*) {
    flex-shrink: 0;
  }
  footer {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 24px 20px;
    border-top: 1px solid var(--line);
  }
</style>
