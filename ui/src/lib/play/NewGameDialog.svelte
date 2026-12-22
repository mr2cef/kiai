<script lang="ts">
  // The one way to start a game: against the computer, or a friend online.
  import type { AiStrength, HumanNet, ModelsInfo, NewGame } from "../types";
  import Dialog from "../ui/Dialog.svelte";
  import Friend from "./Friend.svelte";
  import NewGameForm from "./NewGame.svelte";
  import { needsHumanNet } from "./opponent";

  type Props = {
    opts: NewGame;
    opponent: AiStrength;
    humanNet: HumanNet | null;
    onmodels: (m: ModelsInfo) => void;
    levels: string[];
    responseSteps: number[];
    sizes: number[];
    /** KataGo can play. */
    ready: boolean;
    visits: number;
    evenKomi: number;
    handicapKomi: number;
    /** What a new game would end or lose, in a sentence; asks first. */
    warning: string | null;
    onstart: () => void;
    onerror: (e: unknown) => void;
    onclose: () => void;
  };
  let {
    opts = $bindable(),
    opponent = $bindable(),
    humanNet,
    onmodels,
    levels,
    responseSteps,
    sizes,
    ready,
    visits,
    evenKomi,
    handicapKomi,
    warning,
    onstart,
    onerror,
    onclose,
  }: Props = $props();

  let against = $state<"computer" | "friend">("computer");
  let friend = $state<Friend | null>(null);
  let asked = $state(false);

  let missingNet = $derived(needsHumanNet(opponent) && !humanNet?.installed);

  function choose(a: "computer" | "friend") {
    if (a === against) return;
    friend?.cancel();
    against = a;
    asked = false;
  }

  function close() {
    friend?.cancel();
    onclose();
  }

  function start() {
    if (warning && !asked) asked = true;
    else onstart();
  }
</script>

<Dialog
  title="New game"
  onclose={close}
  footer={against === "computer" ? footer : undefined}
>
  <div class="segmented" role="group" aria-label="Play against">
    <button
      aria-pressed={against === "computer"}
      onclick={() => choose("computer")}>Computer</button
    >
    <button aria-pressed={against === "friend"} onclick={() => choose("friend")}
      >Friend online</button
    >
  </div>
  {#if against === "computer"}
    <NewGameForm
      bind:opts
      bind:opponent
      {humanNet}
      {onmodels}
      {levels}
      {responseSteps}
      {sizes}
      {evenKomi}
      {handicapKomi}
    />
  {:else}
    {#if warning}<p class="small muted">{warning}</p>{/if}
    <Friend bind:this={friend} {sizes} {visits} komi={evenKomi} {onerror} />
  {/if}
</Dialog>

{#snippet footer()}
  {#if asked && warning}<p class="small" role="alert">{warning}</p>{/if}
  <button class="primary" onclick={start} disabled={!ready || missingNet}>
    {missingNet
      ? "Download the human net first"
      : !ready
        ? "Waiting for KataGo…"
        : asked && warning
          ? "Start anyway"
          : "Start game"}
  </button>
{/snippet}

<style>
  .segmented {
    display: flex;
  }
  .primary {
    height: 44px;
  }
</style>
