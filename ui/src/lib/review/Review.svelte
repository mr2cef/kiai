<script lang="ts">
  // Review screen (M3): navigate the analysed game, try variations, see the
  // graph, the summary and the ownership overlay. All logic lives in Rust;
  // this component renders `ReviewState` and calls the review commands.
  import { onMount } from "svelte";
  import { api, pickSgfToSave } from "../api";
  import Board from "../board/Board.svelte";
  import ScoreGraph from "./ScoreGraph.svelte";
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

<section class="board">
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

<aside>
  <header>
    <strong>Review</strong>
    <span class="muted grow">{title}</span>
    <button onclick={onclose} title="Back to playing">✕</button>
  </header>
  <p class="muted small">
    {review.info.size}×{review.info.size} · komi {review.info.komi}
    {#if review.info.result}· {review.info.result}{/if}
    {#if review.info.date}· {review.info.date}{/if}
  </p>

  {#if review.progress.running}
    <div class="progress">
      <progress
        value={review.progress.done}
        max={review.progress.total || undefined}
      ></progress>
      <span class="muted small"
        >KataGo analyses {review.progress.total
          ? `${review.progress.done}/${review.progress.total}`
          : "…"}</span
      >
    </div>
  {/if}

  <ScoreGraph
    nodes={review.nodes}
    line={review.line}
    cursor={review.cursor}
    ongoto={goto}
  />

  <div class="nav">
    <button onclick={() => goto(review.line[0])} title="Start (Home)">⏮</button>
    <button onclick={() => move(-1)} title="Back (←)">◀</button>
    <span class="num">{node.moveNumber}</span>
    <button onclick={() => move(1)} title="Forward (→)">▶</button>
    <button
      onclick={() => goto(review.line[review.line.length - 1])}
      title="End (End)">⏭</button
    >
  </div>
  <div class="nav">
    <button onclick={() => mistake(-1)}>◀ Mistake</button>
    <select bind:value={mistakesOf} aria-label="Whose mistakes">
      <option value="all">Both</option>
      <option value="black"
        >Black{review.human === "black" ? " (you)" : ""}</option
      >
      <option value="white"
        >White{review.human === "white" ? " (you)" : ""}</option
      >
    </select>
    <select bind:value={mistakeGrade} aria-label="From grade">
      <option value="inaccuracy">≥ Inaccuracy</option>
      <option value="mistake">≥ Mistake</option>
      <option value="blunder">Blunders</option>
    </select>
    <button onclick={() => mistake(1)}>Mistake ▶</button>
  </div>

  <div class="card">
    {#if node.gtp}
      <p>
        <strong
          >Move {node.moveNumber}: {node.color === "black" ? "Black" : "White"}
          {node.gtp}</strong
        >
      </p>
      {#if rating}
        <p>
          <span class="grade" style:background={GRADE_COLOR[rating.grade]}
            >{GRADE_LABEL[rating.grade]}</span
          >
          {formatLoss(rating.pointLoss)} points
          {#if rating.best && rating.best !== rating.move}
            · KataGo preferred <strong>{rating.best}</strong>
          {/if}
        </p>
      {:else}
        <p class="muted">Waiting for analysis…</p>
      {/if}
    {:else}
      <p><strong>Start position</strong></p>
    {/if}
    {#if node.scoreLead !== null && node.winrate !== null}
      <p class="muted">
        Score {formatLead(node.scoreLead)} · Black wins {formatPercent(
          node.winrate,
        )}
      </p>
    {/if}
    {#if review.suggestion}
      <p class="muted">
        Next: KataGo plays <strong>{review.suggestion.gtp}</strong>
        {#if review.suggestion.pv.length > 1}({review.suggestion.pv
            .slice(0, 6)
            .join(" ")}){/if}
      </p>
    {/if}
    {#if node.comment}<p class="comment">{node.comment}</p>{/if}
  </div>

  {#if variations.length > 1 || !onMainLine}
    <div class="card">
      <p><strong>Variations</strong></p>
      {#each variations as v (v.id)}
        <button class="var" onclick={() => goto(v.id)}
          >{v.label}: {v.gtp ?? "(no move)"}</button
        >
      {/each}
      {#if !onMainLine}
        <p class="muted small">You are in a variation.</p>
        <button onclick={() => run(api.reviewPromote(review.cursor))}
          >Make main line here</button
        >
        <button onclick={() => run(api.reviewDelete(review.cursor))}
          >Delete variation</button
        >
      {/if}
    </div>
  {/if}
  <p class="muted small">
    Click the board to try your own move; it becomes a variation.
  </p>

  <div class="toggles">
    <label
      ><input type="checkbox" bind:checked={showOwnership} /> Territory</label
    >
    <label
      ><input type="checkbox" bind:checked={showHint} /> KataGo's move</label
    >
    <button onclick={() => run(api.reviewPass())}>Pass</button>
  </div>

  <h3>Summary</h3>
  <table>
    <thead>
      <tr>
        <th></th>
        {#each review.summary as p (p.player)}
          <th
            >{p.player === "black" ? "Black" : "White"}{review.human ===
            p.player
              ? " (you)"
              : ""}</th
          >
        {/each}
      </tr>
    </thead>
    <tbody>
      <tr>
        <td>Accuracy</td>
        {#each review.summary as p (p.player)}
          <td>{p.accuracy === null ? "–" : `${p.accuracy.toFixed(0)} %`}</td>
        {/each}
      </tr>
      <tr>
        <td>Avg. loss</td>
        {#each review.summary as p (p.player)}
          <td
            >{p.averagePointLoss === null
              ? "–"
              : p.averagePointLoss.toFixed(2)}</td
          >
        {/each}
      </tr>
      {#each GRADES as g (g)}
        <tr>
          <td
            ><span class="swatch" style:background={GRADE_COLOR[g]}
            ></span>{GRADE_LABEL[g]}</td
          >
          {#each review.summary as p (p.player)}
            <td>{p.grades[g] ?? 0}</td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
  {#each review.summary as p (p.player)}
    {#if p.biggestMistakes.length}
      <p class="small">
        <strong>{p.player === "black" ? "Black" : "White"}'s biggest:</strong>
        {#each p.biggestMistakes as m (m.moveNumber)}
          {@const id = mainNode(m.moveNumber)}
          <button
            class="link"
            disabled={id === undefined}
            onclick={() => id !== undefined && goto(id)}
            >{m.moveNumber}. {m.move} ({formatLoss(m.pointLoss)})</button
          >
        {/each}
      </p>
    {/if}
  {/each}

  <footer>
    <button class="primary" onclick={saveAs}>Save SGF…</button>
    {#if review.file}<span class="muted small file">{review.file}</span>{/if}
  </footer>
</aside>

<style>
  .board {
    display: grid;
    place-items: center;
    padding: 1rem;
    min-width: 0;
  }
  aside {
    background: #26221e;
    padding: 1rem;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    border-left: 1px solid #3a342d;
  }
  header,
  .nav,
  .toggles,
  footer {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .grow {
    flex: 1;
  }
  .nav .num {
    min-width: 2.5rem;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .muted {
    color: #a59c90;
  }
  .small {
    font-size: 0.8rem;
  }
  p {
    margin: 0.15rem 0;
  }
  .card {
    background: #2e2924;
    border-radius: 8px;
    padding: 0.5rem 0.6rem;
  }
  .grade {
    color: #111;
    border-radius: 4px;
    padding: 0 0.35rem;
    font-weight: 600;
  }
  .comment {
    white-space: pre-wrap;
    border-left: 3px solid #d9a441;
    padding-left: 0.5rem;
    margin-top: 0.4rem;
  }
  .var {
    margin: 0.15rem 0.2rem 0.15rem 0;
  }
  .progress {
    display: grid;
    gap: 0.2rem;
  }
  progress {
    width: 100%;
  }
  h3 {
    font-size: 0.95rem;
    margin: 0.4rem 0 0;
    color: #d9a441;
  }
  table {
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  td,
  th {
    padding: 0.1rem 0.4rem;
    text-align: right;
  }
  td:first-child,
  th:first-child {
    text-align: left;
  }
  .swatch {
    display: inline-block;
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    margin-right: 0.35rem;
  }
  .link {
    background: none;
    border: none;
    color: #3fb6ff;
    padding: 0 0.2rem;
    cursor: pointer;
  }
  .file {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }
</style>
