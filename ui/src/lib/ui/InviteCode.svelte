<script lang="ts">
  // An invitation code: to copy (`readonly`), or to paste a friend's.
  type Props = {
    code: string;
    readonly?: boolean;
    onerror?: (e: unknown) => void;
  };
  let { code = $bindable(), readonly = false, onerror }: Props = $props();

  let copied = $state(false);

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch (e) {
      onerror?.(e);
    }
  }
</script>

<textarea
  rows="5"
  {readonly}
  placeholder="kiai…"
  aria-label="Invitation code"
  spellcheck="false"
  bind:value={code}
></textarea>
{#if readonly}
  <button class="primary" onclick={copy}
    >{copied ? "Copied" : "Copy code"}</button
  >
{/if}

<style>
  textarea {
    width: 100%;
    font-family: ui-monospace, monospace;
    font-size: var(--fs-sm);
    word-break: break-all;
    resize: none;
    padding: 10px 12px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: var(--sunken);
    color: var(--text);
  }
</style>
