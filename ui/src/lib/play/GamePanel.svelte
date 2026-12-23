<script lang="ts">
  // The side panel of a game: the players, KataGo's estimate, the verdict on
  // the last move, and what you can do.
  import { GRADE_LABEL, formatLead, formatPercent } from "../feedback/grades";
  import { gradeColor, prefs } from "../theme/prefs.svelte";
  import type { Color, GameState, RatedMove } from "../types";

  type Props = {
    game: GameState;
    /** Your last move, once rated. */
    rated: RatedMove | null;
    canPass: boolean;
    confirmResign: boolean;
    onpass: () => void;
    onundo: () => void;
    onresign: () => void;
    onhurry: () => void;
    onreview: () => void;
    onnewgame: () => void;
  };
  let {
    game,
    rated,
    canPass,
    confirmResign = $bindable(),
    onpass,
    onundo,
    onresign,
    onhurry,
    onreview,
    onnewgame,
  }: Props = $props();

  let online = $derived(game.online ?? null);

  const name = (g: GameState, c: Color) =>
    c === g.human ? "You" : g.online ? "Friend" : g.opponent;

  function resultText(g: GameState): string {
    const r = g.result!;
    if (r.type === "resign") return `${name(g, r.winner)} won by resignation`;
    if (!r.winner) return "Draw";
    return `${name(g, r.winner)} won by ${r.margin} points`;
  }
</script>

<div class="players">
  {#each ["black", "white"] as const as c (c)}
    {@const turn = !game.result && game.toMove === c}
    <div class="player" class:turn>
      <span class="stone {c}"></span>
      <span class="who" title={name(game, c)}>{name(game, c)}</span>
      {#if c !== game.human && online}
        <span class="faint">{online.connected ? "online" : "offline"}</span>
      {/if}
      <span class="state faint small">
        {#if turn && c !== game.human && game.thinking}
          <span class="dot"></span> thinking
          {#if game.canHurry}
            <button class="quiet now" onclick={onhurry}>Play now</button>
          {/if}
        {:else if turn}
          to play
        {/if}
      </span>
    </div>
  {/each}
</div>

{#if prefs.showWinrate && game.winrate != null}
  {@const black = game.human === "black" ? game.winrate : 1 - game.winrate}
  <div class="balance" title="KataGo's estimate">
    <div class="bar-track">
      <span style:width={formatPercent(black)}></span>
    </div>
    <span class="small muted num"
      >You {formatPercent(game.winrate)}{#if game.scoreLead != null}
        {" "}· {formatLead(game.scoreLead)}{/if}</span
    >
  </div>
{/if}

<div class="verdict" aria-live="polite">
  {#if game.counting}
    <p class="muted">
      {online && !online.host
        ? "Your friend's KataGo is counting…"
        : "KataGo is counting…"}
    </p>
  {:else if game.result}
    <p class="result">{resultText(game)}</p>
    <p class="faint small num">
      Captured: You {game.human === "black"
        ? game.capturesBlack
        : game.capturesWhite} · {name(
        game,
        game.human === "black" ? "white" : "black",
      )}
      {game.human === "black" ? game.capturesWhite : game.capturesBlack}
    </p>
    <div class="after">
      <button class="primary" onclick={onreview}>Review this game</button>
      {#if !online}
        <button class="quiet" onclick={onundo}>Undo last move</button>
      {/if}
    </div>
  {:else if rated}
    {@const r = rated.rating}
    {@const color = gradeColor(r.grade, rated.cue?.color)}
    {#key rated.moveNumber}
      <div class="rating">
        <p class="grade" style:color>{GRADE_LABEL[r.grade]}</p>
        <p class="muted num">
          {r.pointLoss < 0.05
            ? "No points lost"
            : `${r.pointLoss.toFixed(1)} points lost`}
          {#if r.best && r.best.toUpperCase() !== r.move.toUpperCase()}
            · KataGo: {r.best}
          {/if}
        </p>
        {#if r.wasUrgent && r.grade === "brilliant"}
          <p class="faint small">
            Only one move was good here, and you found it.
          </p>
        {/if}
        {#if rated.undone}
          <p class="small">Taken back. Try again.</p>
        {/if}
      </div>
    {/key}
  {/if}
  {#if !game.result && game.lastWasPass && game.toMove === game.human}
    <p class="small passed">
      {online ? "Your friend" : game.opponent} passed. Pass too to end the game.
    </p>
  {/if}
  {#if online && !online.connected && !game.result}
    <p class="notice">
      The connection to your friend is lost. Start a new game or invite them
      again.
    </p>
  {/if}
</div>

<div class="foot">
  {#if !game.result}
    {#if confirmResign}
      <div class="confirm">
        <span>Resign this game?</span>
        <button class="danger" onclick={onresign}>Resign</button>
        <button class="quiet" onclick={() => (confirmResign = false)}
          >Cancel</button
        >
      </div>
    {:else}
      <div class="actions">
        <button
          onclick={onpass}
          disabled={!canPass}
          title={canPass ? undefined : "Wait for your turn"}>Pass</button
        >
        {#if !online}
          <button
            onclick={onundo}
            disabled={game.moveNumber === 0}
            title={game.moveNumber === 0
              ? "No move to take back yet"
              : undefined}>Undo</button
          >
        {/if}
        <button onclick={() => (confirmResign = true)}>Resign</button>
      </div>
    {/if}
  {/if}
  <button class:primary={!game.result} onclick={onnewgame}>New game…</button>
</div>

<style>
  .notice {
    font-size: var(--fs-sm);
    color: var(--text-2);
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--sunken);
    border: 1px solid var(--line-strong);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .players {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .player {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 12px;
    border-radius: var(--radius);
  }
  .player.turn {
    background: var(--raised);
  }
  .who {
    font-weight: 600;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .player:not(.turn) .who {
    font-weight: 500;
    color: var(--text-2);
  }
  .state {
    margin-left: auto;
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .now {
    height: 28px;
    padding: 0 8px;
    margin-right: -8px;
    font-size: var(--fs-sm);
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    animation: breathe 1.4s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      opacity: 0.25;
    }
  }
  .stone {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    flex: none;
  }
  .stone.black {
    background: #121212;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.2);
  }
  .stone.white {
    background: #f2f0ea;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.25);
  }
  .balance {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .bar-track {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: #f2f0ea;
    overflow: hidden;
  }
  .bar-track span {
    display: block;
    height: 100%;
    background: #121212;
    transition: width 0.6s var(--ease);
  }
  .verdict {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 20px;
    border-top: 1px solid var(--line);
    min-height: 100px;
  }
  .rating {
    display: flex;
    flex-direction: column;
    gap: 4px;
    animation: rise 0.2s var(--ease);
  }
  .grade {
    font-size: var(--fs-xl);
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.15;
  }
  .result {
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .after {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 10px;
  }
  .passed {
    color: var(--accent);
  }
  .foot {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .actions {
    display: grid;
    grid-auto-columns: 1fr;
    grid-auto-flow: column;
    gap: 8px;
  }
  .confirm {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
  }
  .confirm span {
    flex: 1;
  }
  .foot > button {
    height: 44px;
  }
</style>
