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
  ±{Math.round(graph.scale)} points · Black above, White below
</p>

<style>
  svg {
    width: 100%;
    height: 110px;
    display: block;
    cursor: pointer;
    border-radius: 6px;
    overflow: hidden;
  }
  .black-half {
    fill: #2b2621;
  }
  .white-half {
    fill: #3a342d;
  }
  .zero {
    stroke: #6b6157;
    stroke-width: 0.5;
  }
  .area {
    fill: rgba(217, 164, 65, 0.25);
  }
  .lead {
    fill: none;
    stroke: #d9a441;
    stroke-width: 1.4;
    vector-effect: non-scaling-stroke;
  }
  .cursor {
    stroke: #3fb6ff;
    stroke-width: 1.5;
    vector-effect: non-scaling-stroke;
  }
  .scale {
    margin: 0.2rem 0 0;
    font-size: 0.75rem;
    color: #a59c90;
  }
</style>
