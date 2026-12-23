<script lang="ts">
  // KataGo's opinion: one line, with the details folded away.
  import { GRADE_LABEL, formatLoss } from "../feedback/grades";
  import { gradeColor, prefs } from "../theme/prefs.svelte";
  import { GRADES, type ReviewState } from "../types";
  import { formatLead, lossInWords } from "./nav";
  import ScoreGraph from "./ScoreGraph.svelte";

  type Props = { review: ReviewState; ongoto: (id: number) => void };
  let { review, ongoto }: Props = $props();

  let node = $derived(review.nodes[review.cursor]);
  let rating = $derived(node.rating);
  let lead = $derived(formatLead(node, prefs.unit));

  /** Node of a main-line move number. */
  function mainNode(moveNumber: number): number | undefined {
    return review.mainLine.find(
      (id) =>
        review.nodes[id].moveNumber === moveNumber && review.nodes[id].color,
    );
  }
  const side = (c: "black" | "white") =>
    `${c === "black" ? "Black" : "White"}${review.human === c ? " (you)" : ""}`;
</script>

<details class="kata" bind:open={prefs.kataOpen}>
  <summary>
    <span class="name">KataGo</span>
    {#if rating}
      <b style:color={gradeColor(rating.grade)}>{GRADE_LABEL[rating.grade]}</b>
    {/if}
    <span class="num">{lead ?? "Waiting for the analysis…"}</span>
  </summary>

  <div class="more">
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
    <div>
      <ScoreGraph
        nodes={review.nodes}
        line={review.line}
        cursor={review.cursor}
        {ongoto}
      />
    </div>
    <div class="segmented" role="group" aria-label="Show leads and losses in">
      <button
        aria-pressed={prefs.unit === "points"}
        onclick={() => (prefs.unit = "points")}>Points</button
      >
      <button
        aria-pressed={prefs.unit === "percent"}
        onclick={() => (prefs.unit = "percent")}>Win chance</button
      >
    </div>
    {#if rating}
      <p class="muted small num">
        {lossInWords(
          rating,
          prefs.unit,
        )}{#if rating.best && rating.best !== rating.move}
          · KataGo: {rating.best}{/if}
      </p>
    {/if}
    {#if review.suggestion}
      <p class="muted small num">
        Next, KataGo plays {review.suggestion.pv.slice(0, 6).join(" ")}
      </p>
    {/if}
    <div>
      <label class="setting"
        ><span>KataGo's moves</span>
        <input type="checkbox" bind:checked={prefs.showCandidates} /></label
      >
      <label class="setting"
        ><span>Territory</span>
        <input type="checkbox" bind:checked={prefs.showTerritory} /></label
      >
    </div>
    <div class="summary">
      {#each review.summary as p (p.player)}
        <div class="player">
          <span class="small muted">{side(p.player)}</span>
          <span class="acc num"
            >{p.accuracy === null ? "–" : p.accuracy.toFixed(0)}<small
              >% accuracy</small
            ></span
          >
          <div class="chips">
            {#each p.biggestMistakes as m (m.moveNumber)}
              {@const id = mainNode(m.moveNumber)}
              <button
                class="mini"
                disabled={id === undefined}
                title={`${GRADE_LABEL[m.grade]}, ${formatLoss(m.pointLoss)} points`}
                onclick={() => id !== undefined && ongoto(id)}
                ><i style:background={gradeColor(m.grade)}></i>{m.moveNumber}
                {m.move}</button
              >
            {/each}
          </div>
        </div>
      {/each}
    </div>
    <table>
      <tbody>
        {#each GRADES as g (g)}
          <tr>
            <td><i style:background={gradeColor(g)}></i>{GRADE_LABEL[g]}</td>
            {#each review.summary as p (p.player)}
              <td class="num" title={side(p.player)}>{p.grades[g] ?? 0}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</details>

<style>
  .kata {
    padding-top: 0;
  }
  summary {
    font-size: var(--fs-sm);
  }
  .name {
    flex: 1;
  }
  b {
    font-weight: 600;
  }
  .more {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 4px 1px 16px;
  }
  .progress {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .segmented {
    display: flex;
  }
  .summary {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .player {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .acc {
    font-size: var(--fs-lg);
    font-weight: 650;
    line-height: 1;
  }
  .acc small {
    font-size: var(--fs-xs);
    font-weight: 400;
    color: var(--text-3);
    margin-left: 2px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  i {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--fs-sm);
  }
  td {
    padding: 3px 0;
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
