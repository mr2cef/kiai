<script lang="ts">
  // Review screen (M3): the analysed game, its graph and summary. All logic
  // lives in Rust; this component renders `ReviewState` and calls the
  // review commands.
  import { onMount, type Snippet } from "svelte";
  import { api } from "../api";
  import Board from "../board/Board.svelte";
  import ScoreGraph from "./ScoreGraph.svelte";
  import Icon from "../ui/Icon.svelte";
  import { isTyping } from "../ui/shortcuts";
  import { GRADE_LABEL, formatLoss } from "../feedback/grades";
  import { gradeColor } from "../theme/prefs.svelte";
  import { findMistake, step, variationLabels } from "./nav";
  import type { Point, ReviewState } from "../types";
  import { GRADES } from "../types";

  type Props = {
    review: ReviewState;
    onupdate: (r: ReviewState) => void;
    onerror: (e: unknown) => void;
    /** A dialog is open over the review: its keys stay quiet. */
    paused?: boolean;
    /** The bar on top of the side panel, shared with the play screen. */
    bar: Snippet;
    onopen: () => void;
    onsave: () => void;
    /** Name of the open SGF file, also while the game is shown. */
    file: string | null;
    hasGame: boolean;
    /** The game on the play screen is not over. */
    running: boolean;
    ongame: () => void;
    onfile: () => void;
  };
  let {
    review,
    onupdate,
    onerror,
    paused = false,
    bar,
    onopen,
    onsave,
    file,
    hasGame,
    running,
    ongame,
    onfile,
  }: Props = $props();

  let showOwnership = $state(true);
  let showHint = $state(false);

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
      ? [{ point: node.point, color: gradeColor(rating.grade) }]
      : [],
  );
  let title = $derived(
    `${review.info.black ?? "Black"} vs ${review.info.white ?? "White"}`,
  );
  let meta = $derived(
    [
      `${review.info.size}×${review.info.size}`,
      `komi ${review.info.komi}`,
      review.info.result,
      review.info.date,
    ]
      .filter(Boolean)
      .join(" · "),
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

  /** Jumps to the next mistake or blunder of the player (both if unknown). */
  function mistake(dir: 1 | -1) {
    const id = findMistake(
      review.nodes,
      review.line,
      review.cursor,
      dir,
      "mistake",
      review.human,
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

  const side = (c: "black" | "white") =>
    `${c === "black" ? "Black" : "White"}${review.human === c ? " (you)" : ""}`;

  onMount(() => {
    const keys = (e: KeyboardEvent) => {
      if (paused || e.defaultPrevented || isTyping(e)) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const k: Record<string, () => void> = {
        ArrowLeft: () => move(-1),
        ArrowRight: () => move(1),
        Home: () => goto(review.line[0]),
        End: () => goto(review.line[review.line.length - 1]),
        PageUp: () => move(-10),
        PageDown: () => move(10),
        ArrowUp: () => mistake(-1),
        ArrowDown: () => mistake(1),
        p: () => run(api.reviewPass()),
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

<aside class="side">
  {@render bar()}

  <div class="head">
    <h2 {title}>{title}</h2>
    <p class="faint small">{meta}</p>
    <div class="files">
      <button onclick={onopen} title="Open SGF (Ctrl O)">Open SGF…</button>
      <button onclick={onsave} title="Save SGF (Ctrl S)">Save SGF…</button>
    </div>
    {#if hasGame && (file || review.source === "file")}
      <div class="segmented" role="group" aria-label="What to review">
        <button aria-pressed={review.source === "game"} onclick={ongame}
          >This game</button
        >
        <button
          class="file"
          aria-pressed={review.source === "file"}
          title={file ?? undefined}
          onclick={onfile}><span>{file ?? "SGF file"}</span></button
        >
      </div>
    {/if}
    {#if running && review.source === "game"}
      <p class="faint small">
        Your game is still running. Switch to Play to continue it.
      </p>
    {/if}
  </div>

  {#if review.progress.running}
    <div class="progress">
      <progress
        value={review.progress.done}
        max={review.progress.total || undefined}
      ></progress>
      <span class="faint small num"
        >Analysing {review.progress.total
          ? `${review.progress.done} of ${review.progress.total}`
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
    <button
      class="icon"
      onclick={() => move(-1)}
      aria-label="Back"
      title="Back (←)"><Icon name="prev" /></button
    >
    <span class="moveno num">Move {node.moveNumber}</span>
    <button
      class="icon"
      onclick={() => move(1)}
      aria-label="Forward"
      title="Forward (→)"><Icon name="next" /></button
    >
    <span class="spacer"></span>
    <span class="faint small">Mistake</span>
    <button
      class="icon"
      onclick={() => mistake(-1)}
      aria-label="Previous mistake"
      title="Previous mistake (↑)"><Icon name="prev" /></button
    >
    <button
      class="icon"
      onclick={() => mistake(1)}
      aria-label="Next mistake"
      title="Next mistake (↓)"><Icon name="next" /></button
    >
  </div>

  <div class="scroll">
    <div class="move">
      {#if node.gtp}
        <p class="faint small">
          {node.color === "black" ? "Black" : "White"}
          {node.gtp}
        </p>
        {#if rating}
          <p class="grade" style:color={gradeColor(rating.grade)}>
            {GRADE_LABEL[rating.grade]}
          </p>
          <p class="muted num">
            {rating.pointLoss < 0.05
              ? "No points lost"
              : `${rating.pointLoss.toFixed(1)} points lost`}
            {#if rating.best && rating.best !== rating.move}
              · KataGo: {rating.best}
            {/if}
          </p>
        {:else}
          <p class="faint">Waiting for the analysis…</p>
        {/if}
      {:else}
        <p class="grade">Start</p>
      {/if}
      {#if showHint && review.suggestion}
        <p class="small">
          <span class="faint">Next, KataGo plays</span>
          <strong>{review.suggestion.gtp}</strong>
          {#if review.suggestion.pv.length > 1}<span class="faint num"
              >· {review.suggestion.pv.slice(1, 6).join(" ")}</span
            >{/if}
        </p>
      {/if}
      {#if node.comment}<p class="comment">{node.comment}</p>{/if}
    </div>

    <div class="toggles">
      <label class="setting"
        ><span>Territory</span>
        <input type="checkbox" bind:checked={showOwnership} /></label
      >
      <label class="setting"
        ><span>KataGo's move</span>
        <input type="checkbox" bind:checked={showHint} /></label
      >
    </div>

    {#if variations.length > 1 || !onMainLine}
      <div class="block">
        <h3>Variations</h3>
        <div class="chips">
          {#each variations as v (v.id)}
            <button class="chip" onclick={() => goto(v.id)}
              ><b>{v.label}</b> {v.gtp ?? "—"}</button
            >
          {/each}
        </div>
        {#if !onMainLine}
          <div class="chips">
            <button onclick={() => run(api.reviewPromote(review.cursor))}
              >Make main line</button
            >
            <button
              class="quiet"
              onclick={() => run(api.reviewDelete(review.cursor))}
              >Delete variation</button
            >
          </div>
        {/if}
      </div>
    {:else}
      <p class="faint small">Click the board to try another move.</p>
    {/if}

    <div class="block">
      <h3>Accuracy</h3>
      <div class="summary">
        {#each review.summary as p (p.player)}
          <div class="player">
            <span class="who small muted"
              ><span class="stone {p.player}"></span>{side(p.player)}</span
            >
            <span class="acc num"
              >{p.accuracy === null ? "–" : p.accuracy.toFixed(0)}<small
                >%</small
              ></span
            >
            {#if p.biggestMistakes.length}
              <div class="chips">
                {#each p.biggestMistakes as m (m.moveNumber)}
                  {@const id = mainNode(m.moveNumber)}
                  <button
                    class="chip"
                    disabled={id === undefined}
                    title={`${GRADE_LABEL[m.grade]}, ${formatLoss(m.pointLoss)} points`}
                    onclick={() => id !== undefined && goto(id)}
                    ><i style:background={gradeColor(m.grade)}
                    ></i>{m.moveNumber}
                    {m.move}</button
                  >
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      </div>
      <details>
        <summary>Moves per grade</summary>
        <table>
          <thead>
            <tr>
              <th></th>
              {#each review.summary as p (p.player)}<th class="faint small"
                  >{p.player === "black" ? "Black" : "White"}</th
                >{/each}
            </tr>
          </thead>
          <tbody>
            {#each GRADES as g (g)}
              <tr>
                <td><i style:background={gradeColor(g)}></i>{GRADE_LABEL[g]}</td
                >
                {#each review.summary as p (p.player)}
                  <td class="num">{p.grades[g] ?? 0}</td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </details>
    </div>
  </div>
</aside>

<style>
  .stage {
    display: grid;
    place-items: center;
    padding: 32px;
    min-width: 0;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
    padding: 12px 20px 0;
    overflow-y: auto;
    background: var(--surface);
    border-left: 1px solid var(--line);
  }
  .head {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .head h2 {
    font-size: var(--fs-md);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .files {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .segmented {
    display: flex;
  }
  .segmented button {
    min-width: 0;
  }
  .file span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .progress {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 2px;
    margin: 0 -8px;
  }
  .moveno {
    min-width: 5.5rem;
    text-align: center;
    font-weight: 500;
  }
  .spacer {
    flex: 1;
  }
  .scroll {
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding-bottom: 20px;
  }
  .move {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 16px;
    border-top: 1px solid var(--line);
    min-height: 96px;
  }
  .grade {
    font-size: var(--fs-xl);
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.15;
  }
  .comment {
    margin-top: 8px;
    white-space: pre-wrap;
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .toggles {
    display: flex;
    flex-direction: column;
  }
  .block {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    height: 28px;
    padding: 0 10px;
    font-size: var(--fs-sm);
    gap: 6px;
  }
  .chip i,
  td i {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .summary {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .player {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: flex-start;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .stone {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
  .stone.black {
    background: #121212;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.25);
  }
  .stone.white {
    background: #f2f0ea;
  }
  .acc {
    font-size: var(--fs-xl);
    font-weight: 650;
    line-height: 1;
  }
  .acc small {
    font-size: var(--fs-md);
    color: var(--text-3);
    margin-left: 2px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--fs-sm);
  }
  th {
    text-align: right;
    font-weight: 500;
  }
  td {
    padding: 4px 0;
    border-top: 1px solid var(--line);
  }
  td:first-child {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  td.num {
    text-align: right;
  }
</style>
