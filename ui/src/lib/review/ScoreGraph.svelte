<script lang="ts">
  // Black's score lead along the current line. Click to jump to a move.
  import type { NodeView } from "../types";
  import { GRADE_COLOR } from "../feedback/grades";
  import { gradeIndex, graphPoints, nodeAtX } from "./nav";

  type Props = {
    nodes: NodeView[];
    line: number[];
    cursor: number;
    ongoto: (id: number) => void;
  };
  let { nodes, line, cursor, ongoto }: Props = $props();

  const W = 300;
  const H = 90;
  /** Moves rated this grade or worse get a dot on the graph. */
  const DOT_FROM = gradeIndex("inaccuracy");

  let graph = $derived(graphPoints(nodes, line, W, H));
  let path = $derived(
    graph.points.map((p, i) => `${i ? "L" : "M"}${p.x},${p.y}`).join(" "),
  );
  let area = $derived(
    graph.points.length
      ? `${path} L${graph.points[graph.points.length - 1].x},${H / 2} L${graph.points[0].x},${H / 2} Z`
      : "",
  );
  let cursorX = $derived(
    (line.indexOf(cursor) / Math.max(1, line.length - 1)) * W,
  );
  let dots = $derived(
    graph.points.filter((p) => {
      const r = nodes[p.id].rating;
      return r && gradeIndex(r.grade) >= DOT_FROM;
    }),
  );

  function click(e: MouseEvent) {
    const svg = e.currentTarget as SVGSVGElement;
    const rect = svg.getBoundingClientRect();
    ongoto(nodeAtX(line, ((e.clientX - rect.left) / rect.width) * W, W));
  }
</script>

<svg
  viewBox={`0 0 ${W} ${H}`}
  preserveAspectRatio="none"
  role="slider"
  aria-label="Score graph: click to jump to a move"
  aria-valuenow={line.indexOf(cursor)}
  tabindex="-1"
  onclick={click}
  onkeydown={() => {}}
>
  <defs>
    <linearGradient id="kiai-graph-area" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#c9a45c" stop-opacity="0.35" />
      <stop offset="50%" stop-color="#c9a45c" stop-opacity="0.05" />
      <stop offset="100%" stop-color="#c9a45c" stop-opacity="0.35" />
    </linearGradient>
  </defs>
  <rect width={W} height={H / 2} class="black-half" />
  <rect y={H / 2} width={W} height={H / 2} class="white-half" />
  <line x1="0" y1={H / 2} x2={W} y2={H / 2} class="zero" />
  {#if area}
    <path d={area} class="area" />
    <path d={path} class="lead" />
  {/if}
  {#each dots as d (d.id)}
    <circle
      cx={d.x}
      cy={d.y}
      r="2.6"
      fill={GRADE_COLOR[nodes[d.id].rating!.grade]}
    />
  {/each}
  <line x1={cursorX} y1="0" x2={cursorX} y2={H} class="cursor" />
</svg>
<p class="scale">
  <span>Black ahead ↑</span><span class="num"
    >±{Math.round(graph.scale)} points</span
  ><span>↓ White ahead</span>
</p>

<style>
  svg {
    width: 100%;
    height: 104px;
    display: block;
    cursor: pointer;
    border-radius: var(--radius);
    overflow: hidden;
    box-shadow: 0 0 0 1px var(--line);
  }
  .black-half {
    fill: var(--ink-0);
  }
  .white-half {
    fill: var(--ink-2);
  }
  .zero {
    stroke: var(--line-3);
    stroke-width: 0.5;
    vector-effect: non-scaling-stroke;
  }
  .area {
    fill: url(#kiai-graph-area);
  }
  .lead {
    fill: none;
    stroke: var(--gold-2);
    stroke-width: 1.3;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .cursor {
    stroke: var(--paper);
    stroke-width: 1;
    opacity: 0.75;
    vector-effect: non-scaling-stroke;
  }
  .scale {
    display: flex;
    justify-content: space-between;
    margin: 0.35rem 0 0;
    font-size: 11px;
    color: var(--paper-3);
  }
</style>
