<script lang="ts">
  // A game against the computer: opponent, board and response time. The
  // dialog around it scrolls and holds the start button.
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
  import { responseIndex, responseLabel, shortTime } from "./response";

  type Props = {
    opts: NewGame;
    opponent: AiStrength;
    /** The human net, once known. */
    humanNet: HumanNet | null;
    onmodels: (m: ModelsInfo) => void;
    levels: string[];
    /** Steps of the response-time slider, in seconds. */
    responseSteps: number[];
    sizes: number[];
    evenKomi: number;
    handicapKomi: number;
  };
  let {
    opts = $bindable(),
    opponent = $bindable(),
    humanNet,
    onmodels,
    levels,
    responseSteps,
    sizes,
    evenKomi,
    handicapKomi,
  }: Props = $props();

  let kind = $derived(kindOf(opponent));
  let needsNet = $derived(needsHumanNet(opponent));
  let missingNet = $derived(needsNet && !humanNet?.installed);
  /** Human-like opponents and KataGo each keep their own response time. */
  let secs = $derived(needsNet ? prefs.thinkingSecsHuman : prefs.thinkingSecs);
  let at = $derived(responseIndex(responseSteps, secs));
  let response = $derived(responseLabel(responseSteps[at] ?? 0));

  function setResponse(index: number) {
    if (needsNet) prefs.thinkingSecsHuman = responseSteps[index];
    else prefs.thinkingSecs = responseSteps[index];
  }
</script>

<section>
  <h3>Opponent</h3>
  <div class="field">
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
</section>

<section>
  <h3>Board</h3>
  <div class="field">
    <span class="label">Size</span>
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
  <label class="setting">
    <span>Handicap <small>Stones for Black at the start</small></span>
    <select bind:value={opts.handicap}>
      <option value={0}>None · komi {evenKomi}</option>
      {#each [2, 3, 4, 5, 6, 7, 8, 9] as h (h)}
        <option value={h}>{h} stones · komi {handicapKomi}</option>
      {/each}
    </select>
  </label>
</section>

{#if responseSteps.length > 1}
  <section>
    <h3>Response time</h3>
    <p class="muted small">
      Makes the game feel natural: like a person, your opponent answers obvious
      moves at once and takes longer over difficult ones. You set the longest
      wait.
    </p>
    <div class="field">
      <span class="label"
        >Longest wait <span class="value">{response}</span></span
      >
      <input
        type="range"
        min="0"
        max={responseSteps.length - 1}
        step="1"
        value={at}
        oninput={(e) => setResponse(Number(e.currentTarget.value))}
        aria-label="Response time, longest wait"
        aria-valuetext={response}
      />
      <div class="scale faint small">
        <span
          >{responseSteps[0] === 0
            ? "Instant"
            : shortTime(responseSteps[0])}</span
        ><span>{shortTime(responseSteps[responseSteps.length - 1])}</span>
      </div>
    </div>
  </section>
{/if}

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  section + section {
    padding-top: 18px;
    border-top: 1px solid var(--line);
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
    margin: -6px 0;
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
</style>
