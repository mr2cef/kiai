<script lang="ts">
  // The new-game form: board, colour and opponent; handicap on request.
  import type { NewGame } from "../types";
  import { prefs } from "../theme/prefs.svelte";
  import { opponentLabel } from "./opponent";
  import { shortTime, thinkingIndex, thinkingLabel } from "./thinking";

  type Props = {
    opts: NewGame;
    /** "full" or a rank like "10k". */
    opponent: string;
    levels: string[];
    /** Steps of the thinking-time slider, in seconds. */
    thinkingSteps: number[];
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
    thinkingSteps,
    sizes,
    ready,
    evenKomi,
    handicapKomi,
    onstart,
  }: Props = $props();

  /** Slider positions: every rank, weakest first, then full strength. */
  let steps = $derived([...levels, "full"]);
  let index = $derived(Math.max(0, steps.indexOf(opponent)));
  let thinkingAt = $derived(thinkingIndex(thinkingSteps, prefs.thinkingSecs));
  let thinking = $derived(thinkingLabel(thinkingSteps[thinkingAt] ?? 0));
</script>

<div class="form">
  <div class="field">
    <span class="label">Board</span>
    <div class="segmented" role="group" aria-label="Board size">
      {#each sizes as s (s)}
        <button aria-pressed={opts.size === s} onclick={() => (opts.size = s)}
          >{s}×{s}</button
        >
      {/each}
    </div>
  </div>

  <div class="field">
    <span class="label">You play</span>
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
    <span class="label"
      >Opponent <span class="value">{opponentLabel(opponent)}</span></span
    >
    <input
      type="range"
      min="0"
      max={steps.length - 1}
      step="1"
      value={index}
      oninput={(e) => (opponent = steps[Number(e.currentTarget.value)])}
      aria-label="Opponent strength"
      aria-valuetext={opponentLabel(opponent)}
    />
    <div class="scale faint small">
      <span>{levels[0] ?? "20k"}</span><span>1d</span><span>Full</span>
    </div>
  </div>

  {#if thinkingSteps.length > 1}
    <div class="field">
      <span class="label"
        >Thinking time <span class="value">{thinking}</span></span
      >
      <input
        type="range"
        min="0"
        max={thinkingSteps.length - 1}
        step="1"
        value={thinkingAt}
        oninput={(e) =>
          (prefs.thinkingSecs = thinkingSteps[Number(e.currentTarget.value)])}
        aria-label="Thinking time"
        aria-valuetext={thinking}
        title="The longest KataGo waits before a difficult move. Obvious moves stay quick."
      />
      <div class="scale faint small">
        <span
          >{thinkingSteps[0] === 0
            ? "Instant"
            : shortTime(thinkingSteps[0])}</span
        ><span>{shortTime(thinkingSteps[thinkingSteps.length - 1])}</span>
      </div>
    </div>
  {/if}

  <details open={opts.handicap > 0}>
    <summary>Handicap</summary>
    <label class="setting">
      <span>Stones for Black</span>
      <select bind:value={opts.handicap}>
        <option value={0}>None · komi {evenKomi}</option>
        {#each [2, 3, 4, 5, 6, 7, 8, 9] as h (h)}
          <option value={h}>{h} stones · komi {handicapKomi}</option>
        {/each}
      </select>
    </label>
  </details>

  <button class="primary start" onclick={onstart} disabled={!ready}>
    {ready ? "Start game" : "Waiting for KataGo…"}
  </button>
</div>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .label {
    font-size: var(--fs-sm);
    font-weight: 500;
    color: var(--text-2);
    display: flex;
    justify-content: space-between;
  }
  .value {
    color: var(--text);
  }
  .segmented {
    display: flex;
  }
  .scale {
    display: flex;
    justify-content: space-between;
  }
  .stone {
    width: 12px;
    height: 12px;
    border-radius: 50%;
  }
  .stone.black {
    background: #111;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.25);
  }
  .stone.white {
    background: #f2f0ea;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.25);
  }
  .start {
    height: 44px;
    margin-top: 4px;
  }
</style>
