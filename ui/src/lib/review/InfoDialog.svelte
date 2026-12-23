<script lang="ts">
  // Players, komi, result and the rest of the game info.
  import Dialog from "../ui/Dialog.svelte";
  import type { ReviewState } from "../types";

  type Props = {
    review: ReviewState;
    onsave: (values: Record<string, string>) => void;
    onclose: () => void;
  };
  let { review, onsave, onclose }: Props = $props();

  const FIELDS: [string, string][] = [
    ["PB", "Black"],
    ["BR", "Black's rank"],
    ["PW", "White"],
    ["WR", "White's rank"],
    ["KM", "Komi"],
    ["RE", "Result"],
    ["DT", "Date"],
    ["GN", "Name of the game"],
    ["EV", "Event"],
    ["PC", "Place"],
  ];
  // The values at the start; a friend's change meanwhile is not shown.
  // svelte-ignore state_referenced_locally
  const before = review.info.details;
  let values = $state<Record<string, string>>(
    Object.fromEntries(FIELDS.map(([id]) => [id, before[id] ?? ""])),
  );

  function save() {
    // Only what was changed: friends may be editing the rest.
    const changed = Object.entries(values).filter(
      ([id, v]) => v !== (before[id] ?? ""),
    );
    if (changed.length) onsave(Object.fromEntries(changed));
    onclose();
  }
</script>

<Dialog title="Game info" width={480} {onclose}>
  <form
    id="info"
    onsubmit={(e) => {
      e.preventDefault();
      save();
    }}
  >
    {#each FIELDS as [id, label] (id)}
      <label
        ><span class="faint small">{label}</span>
        <input type="text" bind:value={values[id]} /></label
      >
    {/each}
  </form>
  {#snippet footer()}
    <button class="primary" type="submit" form="info">Save</button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  input {
    width: 100%;
  }
</style>
