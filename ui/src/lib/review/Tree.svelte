<script lang="ts">
  // The variation tree. Only the visible part is drawn: a game with many
  // variations has thousands of nodes.
  import type { NodeView } from "../types";
  import { gradeColor } from "../theme/prefs.svelte";
  import { inWords, signOf } from "./notes";
  import { layoutTree } from "./tree";

  type Props = {
    nodes: NodeView[];
    cursor: number;
    ongoto: (id: number) => void;
  };
  let { nodes, cursor, ongoto }: Props = $props();

  const CELL = 24;
  const PAD = 14;
  const R = 9;
  const HEIGHT = 104;

  let box: HTMLElement;
  let left = $state(0);
  let top = $state(0);
  let width = $state(320);

  let tree = $derived(layoutTree(nodes));
  let places = $derived(new Map(tree.nodes.map((n) => [n.id, n])));
  const px = (cells: number) => PAD + cells * CELL;
  let visible = $derived(
    tree.nodes.filter(
      (n) =>
        px(n.x) > left - CELL &&
        px(n.x) < left + width + CELL &&
        px(n.y) > top - CELL &&
        px(n.y) < top + HEIGHT + CELL,
    ),
  );
  let lines = $derived(
    tree.nodes
      .map((n) => {
        const parent = nodes[n.id].parent;
        const p = parent === null ? null : places.get(parent);
        if (!p || px(n.x) < left - CELL || px(p.x) > left + width + CELL)
          return "";
        const bend = p.y === n.y ? "" : `V${px(n.y) - R}`;
        return `M${px(p.x)},${px(p.y)}${bend}L${px(n.x)},${px(n.y)}`;
      })
      .join(""),
  );

  $effect(() => {
    const at = places.get(cursor);
    if (!at) return;
    // Moves only as far as needed: the tree must not jump at every step.
    const show = (now: number, size: number, p: number, edge: number) =>
      p < now + edge ? p - edge : p > now + size - edge ? p - size + edge : now;
    box.scrollLeft = show(box.scrollLeft, box.clientWidth, px(at.x), 60);
    box.scrollTop = show(box.scrollTop, box.clientHeight, px(at.y), 20);
  });

  function click(e: MouseEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const x = Math.round((e.clientX - r.left - PAD) / CELL);
    const y = Math.round((e.clientY - r.top - PAD) / CELL);
    const n = tree.nodes.find((n) => n.x === x && n.y === y);
    if (n) ongoto(n.id);
  }

  function describe(n: NodeView): string {
    const move = n.gtp ? `Move ${n.moveNumber}, ${n.gtp}` : "Position";
    return [move, n.name, inWords(n), n.comment && "with a comment"]
      .filter(Boolean)
      .join(", ");
  }
</script>

<div
  class="tree"
  style:height={`${HEIGHT}px`}
  bind:this={box}
  bind:clientWidth={width}
  onscroll={() => ((left = box.scrollLeft), (top = box.scrollTop))}
>
  <!-- The arrow keys walk through the tree; see Review.svelte. -->
  <svg
    width={px(tree.width - 1) + PAD}
    height={px(tree.height - 1) + PAD}
    role="presentation"
    onclick={click}
  >
    <path d={lines} class="lines" />
    {#each visible as n (n.id)}
      {@const v = nodes[n.id]}
      {@const sign = signOf(v)}
      <g transform={`translate(${px(n.x)} ${px(n.y)})`}>
        <title>{describe(v)}</title>
        {#if n.id === cursor}<circle r={R + 2.5} class="cursor" />{/if}
        <circle r={R} class={v.color ?? "none"} class:noted={!!v.comment} />
        {#if v.color}
          <text class={v.color} y="3">{v.moveNumber}</text>
        {/if}
        {#if v.hotspot}<text class="key" x={R - 1} y={R + 3}>★</text>{/if}
        {#if sign}
          <rect
            x={R - 7}
            y={-R - 4}
            width="13"
            height="11"
            rx="5"
            class="sign"
            fill={gradeColor(sign.like)}
          />
          <text class="sign" x={R - 0.5} y={-R + 4.5}>{sign.sign}</text>
        {/if}
      </g>
    {/each}
  </svg>
</div>

<style>
  .tree {
    overflow: auto;
    flex: none;
    background: var(--sunken);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  svg {
    display: block;
    cursor: pointer;
    user-select: none;
  }
  .lines {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }
  circle {
    stroke: var(--text-3);
    stroke-width: 1;
  }
  circle.black {
    fill: #0c0c0c;
  }
  circle.white {
    fill: #efece4;
  }
  circle.none {
    fill: var(--line-strong);
  }
  circle.noted {
    stroke: var(--accent);
    stroke-width: 2;
  }
  circle.cursor {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.5;
  }
  rect.sign {
    stroke: var(--sunken);
    stroke-width: 1.5;
  }
  text {
    font-size: 9px;
    text-anchor: middle;
    pointer-events: none;
  }
  text.black {
    fill: #ddd;
  }
  text.white {
    fill: #222;
  }
  text.sign {
    font-weight: 700;
    fill: #14100a;
  }
  text.key {
    font-size: 12px;
    fill: var(--accent);
    stroke: var(--sunken);
    stroke-width: 2;
    paint-order: stroke;
  }
</style>
