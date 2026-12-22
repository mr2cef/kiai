<script lang="ts">
  // The new-game form: board, colour and opponent; handicap on request.
  import type { AiStrength, HumanNet, ModelsInfo, NewGame } from "../types";
  import HumanNetBox from "../setup/HumanNet.svelte";
  import { prefs } from "../theme/prefs.svelte";
  import {
    KINDS,
    PERIODS,
    atLevel,
    kindOf,
    levelIndex,
    levelLabel,
    needsHumanNet,
    withKind,
  } from "./opponent";
  import { shortTime, thinkingIndex, thinkingLabel } from "./thinking";

  type Props = {
    opts: NewGame;
    opponent: AiStrength;
    /** The human net, once known. */
    humanNet: HumanNet | null;
    onmodels: (m: ModelsInfo) => void;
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
    humanNet,
    onmodels,
    levels,
    thinkingSteps,
    sizes,
    ready,
    evenKomi,
    handicapKomi,
    onstart,
  }: Props = $props();

  let kind = $derived(kindOf(opponent));
  let needsNet = $derived(needsHumanNet(opponent));
  let missingNet = $derived(needsNet && !humanNet?.installed);
  /** Human-like opponents and KataGo each keep their own thinking time. */
  let thinkingSecs = $derived(
    needsNet ? prefs.thinkingSecsHuman : prefs.thinkingSecs,
  );
  let thinkingAt = $derived(thinkingIndex(thinkingSteps, thinkingSecs));
  let thinking = $derived(thinkingLabel(thinkingSteps[thinkingAt] ?? 0));

  function setThinking(index: number) {
    if (needsNet) prefs.thinkingSecsHuman = thinkingSteps[index];
    else prefs.thinkingSecs = thinkingSteps[index];
  }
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
    <span class="label">Opponent</span>
    <div class="segmented" role="group" aria-label="Opponent">
      {#each KINDS as k (k.id)}
        <button
          aria-pressed={kind === k.id}
          onclick={() => (opponent = withKind(opponent, k.id))}
          >{k.label}</button
        >
      {/each}
    </div>
    <p class="faint small">{KINDS.find((k) => k.id === kind)?.hint}</p>
  </div>

  {#if missingNet && humanNet}
    <HumanNetBox net={humanNet} onchange={onmodels} />
  {/if}

  {#if opponent.type === "pro"}
    <div class="field">
      <span class="label">Period</span>
      <div class="segmented" role="group" aria-label="Period">
        {#each PERIODS as p (p.year)}
          <button
            aria-pressed={opponent.year === p.year}
            onclick={() => (opponent = { type: "pro", year: p.year })}
            >{p.label}</button
          >
        {/each}
      </div>
    </div>
  {:else}
    <div class="field">
      <span class="label"
        >{kind === "human" ? "Rank" : "Strength"}
        <span class="value">{levelLabel(opponent)}</span></span
      >
      <input
        type="range"
        min="0"
        max={kind === "human" ? levels.length - 1 : levels.length}
        step="1"
        value={levelIndex(levels, opponent)}
        oninput={(e) =>
          (opponent = atLevel(levels, opponent, Number(e.currentTarget.value)))}
        aria-label="Opponent strength"
        aria-valuetext={levelLabel(opponent)}
      />
      <div class="scale faint small">
        <span>{levels[0] ?? "20k"}</span><span>1d</span><span
          >{kind === "human"
            ? (levels[levels.length - 1] ?? "9d")
            : "Full"}</span
        >
      </div>
    </div>
  {/if}
  {#if opponent.type === "human"}
    <label class="setting classic">
      <span
        >Classic openings <small>The style from before AlphaZero</small></span
      >
      <input
        type="checkbox"
        checked={opponent.classic}
        onchange={(e) => {
          if (opponent.type === "human")
            opponent = { ...opponent, classic: e.currentTarget.checked };
        }}
      />
    </label>
  {/if}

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
        oninput={(e) => setThinking(Number(e.currentTarget.value))}
        aria-label="Thinking time"
        aria-valuetext={thinking}
        title="The longest wait before a difficult move. Obvious moves stay quick."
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

  <button
    class="primary start"
    onclick={onstart}
    disabled={!ready || missingNet}
  >
    {missingNet
      ? "Download the human net first"
      : ready
        ? "Start game"
        : "Waiting for KataGo…"}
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
  .segmented button {
    padding: 0 6px;
  }
  .classic {
    margin: -12px 0;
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
