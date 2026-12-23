<script lang="ts">
  import Dialog from "../ui/Dialog.svelte";

  type Props = {
    last: number;
    ongo: (n: number) => void;
    onclose: () => void;
  };
  let { last, ongo, onclose }: Props = $props();
  let number = $state<number | null>(null);
  const focus = (e: HTMLInputElement) => e.focus();
</script>

<Dialog title="Go to a move" width={300} {onclose}>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      if (number !== null) ongo(number);
    }}
  >
    <input
      type="number"
      aria-label="Move number"
      placeholder="0 – {last}"
      min="0"
      max={last}
      required
      bind:value={number}
      use:focus
    />
    <button class="primary" type="submit">Go</button>
  </form>
</Dialog>

<style>
  form {
    display: flex;
    gap: 8px;
  }
  input {
    flex: 1;
  }
</style>
