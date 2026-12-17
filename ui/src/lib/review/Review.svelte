<script lang="ts">
  // Review screen (M3): navigate the analysed game, try variations, see the
  // graph, the summary and the ownership overlay. All logic lives in Rust;
  // this component renders `ReviewState` and calls the review commands.
  import { onMount } from "svelte";
  import { api, pickSgfToSave } from "../api";
  import Board from "../board/Board.svelte";
  import ScoreGraph from "./ScoreGraph.svelte";
  import Icon from "../ui/Icon.svelte";
  import {
    GRADE_COLOR,
    GRADE_LABEL,
    formatLoss,
    formatPercent,
  } from "../feedback/grades";
  import { findMistake, formatLead, step, variationLabels } from "./nav";
  import type { Color, Grade, Point, ReviewState } from "../types";
  import { GRADES } from "../types";

  type Props = {
    review: ReviewState;
    onupdate: (r: ReviewState) => void;
    onerror: (e: unknown) => void;
    onclose: () => void;
  };
  let { review, onupdate, onerror, onclose }: Props = $props();

  let showOwnership = $state(true);
  let showHint = $state(false);
  /** Which player's mistakes "next mistake" jumps to. */
  let mistakesOf = $state<"all" | Color>("all");
  let mistakeGrade = $state<Grade>("mistake");

  let node = $derived(review.nodes[review.cursor]);
  let rating = $derived(node.rating);
  let onMainLine = $derived(review.mainLine.includes(review.cursor));
  let variations = $derived(variationLabels(review.nodes, review.cursor));
  let labels = $derived(
    variations.length > 1
      ? variations
          .filter((v) => v.point)
          .map((v) => ({ point: v.point as Point, label: v.label }))
      : [],
  );
  let marks = $derived(
    rating && node.point
      ? [{ point: node.point, color: GRADE_COLOR[rating.grade] }]
      : [],
  );
  let title = $derived(
    `${review.info.black ?? "Black"} vs ${review.info.white ?? "White"}`,
  );

  async function run(p: Promise<ReviewState>) {
    try {
      onupdate(await p);
    } catch (e) {
      onerror(e);
    }
  }

  const goto = (id: number) => run(api.reviewGoto(id));
  const play = (p: Point) => run(api.reviewPlay(p));

  function move(dir: number) {
    const next = step(review.line, review.cursor, dir);
    if (next !== review.cursor) goto(next);
  }

  function mistake(dir: 1 | -1) {
    const player = mistakesOf === "all" ? null : mistakesOf;
    const id = findMistake(
      review.nodes,
      review.line,
      review.cursor,
      dir,
      mistakeGrade,
      player,
    );
    if (id !== null) goto(id);
  }

  /** Node of a main-line move number (for the summary's mistake list). */
  function mainNode(moveNumber: number): number | undefined {
    return review.mainLine.find(
      (id) =>
        review.nodes[id].moveNumber === moveNumber && review.nodes[id].color,
    );
  }

  async function saveAs() {
    const name = review.file ?? `kiai-${review.info.date ?? "game"}.sgf`;
    const path = await pickSgfToSave(name);
    if (path) run(api.reviewSave(path));
  }

  onMount(() => {
    const keys = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.closest("input, select, textarea")) return;
      const k: Record<string, () => void> = {
        ArrowLeft: () => move(-1),
        ArrowRight: () => move(1),
        Home: () => goto(review.line[0]),
        End: () => goto(review.line[review.line.length - 1]),
        PageUp: () => move(-10),
        PageDown: () => move(10),
      };
      if (k[e.key]) {
        e.preventDefault();
        k[e.key]();
      }
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  });
</script>

<section class="stage">
  <Board
    size={review.info.size}
    stones={review.stones}
    lastMove={review.lastMove}
    ratings={[]}
    ghost={review.toMove}
    flash={null}
    onplay={play}
    ownership={showOwnership ? review.ownership : null}
    hint={showHint ? (review.suggestion?.point ?? null) : null}
    {labels}
    {marks}
  />
</section>

<aside class="panel">
  <header>
    <button class="icon back" onclick={onclose} title="Back to playing">
      <Icon name="prev" size={18} />
    </button>
    <div class="title">
      <span class="eyebrow">Review</span>
      <h2>{title}</h2>
      <p class="faint meta">
        {review.info.size}×{review.info.size} · komi {review.info.komi}
        {#if review.info.result}· {review.info.result}{/if}
        {#if review.info.date}· {review.info.date}{/if}
      </p>
    </div>
  </header>

  {#if review.progress.running}
    <div class="progress">
      <progress
        value={review.progress.done}
        max={review.progress.total || undefined}
      ></progress>
      <span class="faint small num"
        >KataGo analyses {review.progress.total
          ? `${review.progress.done} of ${review.progress.total}`
          : "…"}</span
      >
    </div>
  {/if}

  <div class="graph">
    <ScoreGraph
      nodes={review.nodes}
      line={review.line}
      cursor={review.cursor}
      ongoto={goto}
    />
  </div>

  <div class="nav">
    <button
      class="icon"
      onclick={() => goto(review.line[0])}
      title="Start (Home)"
      aria-label="Start"><Icon name="first" /></button
    >
    <button
      class="icon"
      onclick={() => move(-1)}
      title="Back (←)"
      aria-label="Back"><Icon name="prev" /></button
    >
    <span class="moveno num"
      ><span class="faint">Move</span> {node.moveNumber}</span
    >
    <button
      class="icon"
      onclick={() => move(1)}
      title="Forward (→)"
      aria-label="Forward"><Icon name="next" /></button
    >
    <button
      class="icon"
      onclick={() => goto(review.line[review.line.length - 1])}
      title="End (End)"
      aria-label="End"><Icon name="last" /></button
    >
  </div>

  <div class="mistakes">
    <button class="ghost" onclick={() => mistake(-1)} title="Previous mistake"
      ><Icon name="prev" size={14} /></button
    >
    <select bind:value={mistakeGrade} aria-label="From grade">
      <option value="inaccuracy">Inaccuracies</option>
      <option value="mistake">Mistakes</option>
      <option value="blunder">Blunders</option>
    </select>
    <span class="faint small">of</span>
    <select bind:value={mistakesOf} aria-label="Whose mistakes">
      <option value="all">both</option>
      <option value="black"
        >Black{review.human === "black" ? " (you)" : ""}</option
      >
      <option value="white"
        >White{review.human === "white" ? " (you)" : ""}</option
      >
    </select>
    <button class="ghost" onclick={() => mistake(1)} title="Next mistake"
      ><Icon name="next" size={14} /></button
    >
  </div>

  <div class="scroll">
    <div
      class="card"
      style:--accent={rating ? GRADE_COLOR[rating.grade] : "transparent"}
    >
      {#if node.gtp}
        <span class="eyebrow"
          >Move {node.moveNumber} · {node.color === "black" ? "Black" : "White"}
          {node.gtp}</span
        >
        {#if rating}
          <div class="grade" style:color={GRADE_COLOR[rating.grade]}>
            {GRADE_LABEL[rating.grade]}
          </div>
          <div class="detail">
            <span class="num"
              >{rating.pointLoss < 0.05
                ? "No points lost"
                : `${formatLoss(rating.pointLoss)} points`}</span
            >
            {#if rating.best && rating.best !== rating.move}
              <span class="faint">KataGo: {rating.best}</span>
            {/if}
          </div>
        {:else}
          <p class="faint">Waiting for analysis…</p>
        {/if}
      {:else}
        <span class="eyebrow">Start position</span>
        <div class="grade">Before the first move</div>
      {/if}
      {#if node.scoreLead !== null && node.winrate !== null}
        <p class="faint small num line">
          Score {formatLead(node.scoreLead)} · Black wins {formatPercent(
            node.winrate,
          )}
        </p>
      {/if}
      {#if review.suggestion}
        <p class="small line">
          <span class="faint">Next, KataGo plays</span>
          <strong>{review.suggestion.gtp}</strong>
          {#if review.suggestion.pv.length > 1}<span class="faint num"
              >· {review.suggestion.pv.slice(1, 6).join(" ")}</span
            >{/if}
        </p>
      {/if}
      {#if node.comment}<p class="comment">{node.comment}</p>{/if}
    </div>

    {#if variations.length > 1 || !onMainLine}
      <div class="block">
        <span class="eyebrow">Variations</span>
        <div class="chips">
          {#each variations as v (v.id)}
            <button class="chip" onclick={() => goto(v.id)}
              ><b>{v.label}</b> {v.gtp ?? "—"}</button
            >
          {/each}
        </div>
        {#if !onMainLine}
          <p class="faint small">You are in a variation.</p>
          <div class="chips">
            <button onclick={() => run(api.reviewPromote(review.cursor))}
              >Make main line</button
            >
            <button
              class="ghost"
              onclick={() => run(api.reviewDelete(review.cursor))}
              >Delete</button
            >
          </div>
        {/if}
      </div>
    {/if}

    <div class="toggles">
      <label
        ><input type="checkbox" bind:checked={showOwnership} /> Territory</label
      >
      <label><input type="checkbox" bind:checked={showHint} /> Best move</label>
      <button class="ghost pass" onclick={() => run(api.reviewPass())}
        >Pass</button
      >
    </div>
    <p class="faint small hint">
      Click the board to try your own move. It becomes a variation.
    </p>

    <div class="block">
      <span class="eyebrow">Summary</span>
      <div class="summary">
        {#each review.summary as p (p.player)}
          <div class="side">
            <div class="who">
              <span class="stone {p.player}"></span>
              {p.player === "black" ? "Black" : "White"}{review.human ===
              p.player
                ? " · you"
                : ""}
            </div>
            <div class="acc num" title="Accuracy">
              {p.accuracy === null ? "–" : p.accuracy.toFixed(0)}<span>%</span>
            </div>
            <div class="faint small num">
              {p.averagePointLoss === null
                ? "–"
                : p.averagePointLoss.toFixed(2)} pts lost per move
            </div>
          </div>
        {/each}
      </div>
      <table>
        <tbody>
          {#each GRADES as g (g)}
            <tr>
              <td
                ><i class="swatch" style:background={GRADE_COLOR[g]}
                ></i>{GRADE_LABEL[g]}</td
              >
              {#each review.summary as p (p.player)}
                <td class="num">{p.grades[g] ?? 0}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
      {#each review.summary as p (p.player)}
        {#if p.biggestMistakes.length}
          <div class="biggest">
            <span class="faint small"
              >{p.player === "black" ? "Black" : "White"}'s biggest</span
            >
            <div class="chips">
              {#each p.biggestMistakes as m (m.moveNumber)}
                {@const id = mainNode(m.moveNumber)}
                <button
                  class="chip"
                  disabled={id === undefined}
                  onclick={() => id !== undefined && goto(id)}
                  ><i class="swatch" style:background={GRADE_COLOR[m.grade]}
                  ></i>{m.moveNumber}. {m.move}
                  <span class="faint num">{formatLoss(m.pointLoss)}</span
                  ></button
                >
              {/each}
            </div>
          </div>
        {/if}
      {/each}
    </div>
  </div>

  <footer>
    <button class="save" onclick={saveAs}
      ><Icon name="save" size={15} /> Save SGF</button
    >
    {#if review.file}<span class="faint small file" title={review.file}
        >{review.file.split(/[\\/]/).pop()}</span
      >{/if}
  </footer>
</aside>

<style>
  .stage {
    display: grid;
    place-items: center;
    padding: 2.5rem;
    min-width: 0;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    padding: 1.2rem 1.5rem 1rem;
    background: linear-gradient(
      180deg,
      rgba(35, 31, 26, 0.55),
      rgba(26, 23, 19, 0.75)
    );
    border-left: 1px solid var(--line);
    box-shadow: -30px 0 60px -30px rgba(0, 0, 0, 0.6);
    min-height: 0;
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 0.5rem;
  }
  .back {
    margin: 0.55rem 0 0 -0.5rem;
  }
  .title {
    min-width: 0;
  }
  h2 {
    font-size: 1.55rem;
    line-height: 1.15;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    margin: 0.15rem 0 0;
    font-size: 12px;
  }
  .small {
    font-size: 12px;
  }
  .progress {
    display: grid;
    gap: 0.35rem;
  }
  .graph {
    margin: 0 -0.25rem;
  }

  .nav {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.25rem;
  }
  .moveno {
    min-width: 5.5rem;
    text-align: center;
    font-family: var(--serif);
    font-size: 1.25rem;
  }
  .moveno .faint {
    font-size: 0.95rem;
  }
  .mistakes {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
  }
  .mistakes select {
    font-size: 12px;
    padding-top: 0.22rem;
    padding-bottom: 0.22rem;
  }
  .mistakes button {
    padding: 0.3rem 0.45rem;
    line-height: 0;
  }

  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 1.1rem;
    margin-right: -0.6rem;
    padding-right: 0.6rem;
  }

  .card {
    position: relative;
    padding: 0.85rem 1rem 0.9rem;
    border-radius: var(--radius);
    background: linear-gradient(180deg, var(--ink-3), var(--ink-2));
    border: 1px solid var(--line);
    overflow: hidden;
    flex: none;
  }
  .card::before {
    content: "";
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--accent);
  }
  .card::after {
    content: "";
    position: absolute;
    inset: 0;
    background: radial-gradient(
      90% 120% at 0% 0%,
      color-mix(in srgb, var(--accent) 14%, transparent),
      transparent 60%
    );
    pointer-events: none;
  }
  .grade {
    font-family: var(--serif);
    font-size: 1.9rem;
    line-height: 1.15;
  }
  .detail {
    display: flex;
    gap: 0.9rem;
    color: var(--paper-2);
  }
  .line {
    margin: 0.45rem 0 0;
  }
  .comment {
    white-space: pre-wrap;
    margin: 0.6rem 0 0;
    padding-left: 0.7rem;
    border-left: 1px solid var(--gold);
    font-family: var(--serif);
    font-style: italic;
    font-size: 1.05rem;
    color: var(--paper);
  }

  .block {
    display: grid;
    gap: 0.6rem;
  }
  .block p {
    margin: 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.25rem 0.6rem;
    font-size: 12px;
    border-radius: 999px;
  }
  .chip b {
    color: var(--gold-2);
    font-weight: 600;
  }

  .toggles {
    display: flex;
    align-items: center;
    gap: 1rem;
  }
  .toggles label {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    cursor: pointer;
    color: var(--paper-2);
  }
  .toggles .pass {
    margin-left: auto;
    padding: 0.3rem 0.6rem;
  }
  .hint {
    margin: -0.6rem 0 0;
  }

  .summary {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.6rem;
  }
  .side {
    padding: 0.7rem 0.8rem;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--ink-2);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    color: var(--paper-2);
    font-size: 12.5px;
  }
  .acc {
    font-family: var(--serif);
    font-size: 2.2rem;
    line-height: 1.1;
    margin-top: 0.2rem;
  }
  .acc span {
    font-size: 1.1rem;
    color: var(--paper-3);
    margin-left: 0.1rem;
  }
  .stone {
    width: 11px;
    height: 11px;
    border-radius: 50%;
  }
  .stone.black {
    background: radial-gradient(circle at 35% 30%, #666, #0a0a0a 70%);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12);
  }
  .stone.white {
    background: radial-gradient(circle at 35% 30%, #fff, #cfc7b6 80%);
  }
  table {
    border-collapse: collapse;
    font-size: 12.5px;
    width: 100%;
  }
  td {
    padding: 0.28rem 0.2rem;
    border-bottom: 1px solid var(--line);
    text-align: right;
    width: 25%;
  }
  td:first-child {
    text-align: left;
    width: 50%;
    color: var(--paper-2);
  }
  .swatch {
    display: inline-block;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    margin-right: 0.5rem;
    vertical-align: 1px;
  }
  .chip .swatch {
    margin-right: 0;
  }
  .biggest {
    display: grid;
    gap: 0.35rem;
  }

  footer {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding-top: 0.8rem;
    border-top: 1px solid var(--line);
  }
  .save {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    border-color: rgba(201, 164, 92, 0.45);
    color: var(--gold-2);
  }
  .save:hover:not(:disabled) {
    border-color: var(--gold);
    background: var(--gold-soft);
  }
  .file {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
</style>
