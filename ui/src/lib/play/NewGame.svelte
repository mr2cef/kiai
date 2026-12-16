<script lang="ts">
  // The new-game form: board, colour, handicap, opponent strength, depth.
  // Used inline on the welcome screen and in the "New game" dialog.
  import type { NewGame } from "../types";
  import { opponentLabel } from "./opponent";

  type Props = {
    opts: NewGame;
    /** "full" or a rank like "10k". */
    opponent: string;
    levels: string[];
    sizes: number[];
    ready: boolean;
    evenKomi: number;
    handicapKomi: number;
    onstart: () => void;
  };
  let {
    opts = $bindable(),
    opponent = $bindable(),
    levels,
    sizes,
    ready,
    evenKomi,
    handicapKomi,
    onstart,
  }: Props = $props();

  /** Slider positions: every rank, weakest first, then full strength. */
  let steps = $derived([...levels, "full"]);
  let index = $derived(Math.max(0, steps.indexOf(opponent)));

  const DEPTHS = [
    { visits: 50, label: "Fast" },
    { visits: 200, label: "Normal" },
    { visits: 800, label: "Deep" },
  ];
</script>

<div class="form">
  <div class="field">
    <span class="eyebrow">Board</span>
    <div class="segmented" role="group" aria-label="Board size">
      {#each sizes as s (s)}
        <button aria-pressed={opts.size === s} onclick={() => (opts.size = s)}
          >{s}×{s}</button
        >
      {/each}
    </div>
  </div>

  <div class="field">
    <span class="eyebrow">You play</span>
    <div class="segmented" role="group" aria-label="Your colour">
      <button
        aria-pressed={opts.human === "black"}
        onclick={() => (opts.human = "black")}
        ><span class="stone black"></span>Black</button
      >
      <button
        aria-pressed={opts.human === "white"}
        onclick={() => (opts.human = "white")}
        ><span class="stone white"></span>White</button
      >
    </div>
  </div>

  <div class="field">
    <span class="eyebrow">Opponent</span>
    <div class="strength">
      <span class="level">{opponentLabel(opponent)}</span>
      <input
        type="range"
        min="0"
        max={steps.length - 1}
        step="1"
        value={index}
        oninput={(e) => (opponent = steps[Number(e.currentTarget.value)])}
        aria-label="Opponent strength"
      />
      <div class="scale faint">
        <span>{levels[0] ?? "20k"}</span><span>1d</span><span>Full</span>
      </div>
    </div>
  </div>

  <div class="row2">
    <label class="field">
      <span class="eyebrow">Handicap</span>
      <select bind:value={opts.handicap}>
        <option value={0}>None · komi {evenKomi}</option>
        {#each [2, 3, 4, 5, 6, 7, 8, 9] as h (h)}
          <option value={h}>{h} stones · komi {handicapKomi}</option>
        {/each}
      </select>
    </label>
    <div class="field">
      <span class="eyebrow">Analysis</span>
      <div class="segmented" role="group" aria-label="Analysis depth">
        {#each DEPTHS as d (d.visits)}
          <button
            aria-pressed={opts.visits === d.visits}
            title={`${d.visits} visits`}
            onclick={() => (opts.visits = d.visits)}>{d.label}</button
          >
        {/each}
      </div>
    </div>
  </div>

  <button class="primary start" onclick={onstart} disabled={!ready}>
    Begin
  </button>
</div>

<style>
  .form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 1.15rem;
  }
  .field {
    display: grid;
    gap: 0.45rem;
  }
  .field .segmented {
    display: flex;
    min-width: 0;
  }
  .field .segmented button {
    min-width: 0;
    padding-left: 0.4rem;
    padding-right: 0.4rem;
  }
  .row2 {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 1.15rem;
  }
  .stone {
    display: inline-block;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    margin-right: 0.45rem;
    vertical-align: -1px;
  }
  .stone.black {
    background: radial-gradient(circle at 35% 30%, #666, #0a0a0a 70%);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12);
  }
  .stone.white {
    background: radial-gradient(circle at 35% 30%, #fff, #cfc7b6 80%);
  }
  .strength {
    display: grid;
    gap: 0.15rem;
  }
  .level {
    font-family: var(--serif);
    font-size: 1.45rem;
    line-height: 1.1;
    color: var(--paper);
  }
  .strength input {
    width: 100%;
  }
  .scale {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
  }
  .start {
    margin-top: 0.3rem;
    padding: 0.7rem;
    font-size: 14px;
    letter-spacing: 0.04em;
  }
</style>
