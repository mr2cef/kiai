<script lang="ts">
  import type { Color, Point, RatedMove } from "../types";
  import { GRADE_COLOR } from "../feedback/grades";
  import { columnLabels, starPoints } from "./geometry";

  type Props = {
    size: number;
    stones: (Color | null)[][];
    lastMove: Point | null;
    ratings: RatedMove[];
    /** Color of the ghost stone; null disables input. */
    ghost: Color | null;
    /** Bumped to trigger the board-edge flash. */
    flash: { color: string; key: number } | null;
    onplay: (p: Point) => void;
  };

  let { size, stones, lastMove, ratings, ghost, flash, onplay }: Props =
    $props();

  // Coordinates: grid line i sits at i + 1; the margin holds labels.
  const pad = 1;
  let span = $derived(size - 1 + 2 * pad);
  let hover = $state<Point | null>(null);
  let cols = $derived(columnLabels(size));
  let stars = $derived(starPoints(size));

  /** Markers for rated stones that are still on the board. */
  let markers = $derived(
    ratings
      .filter((r) => r.point && r.cue && r.cue.visual !== "none")
      .filter((r) => stones[r.point!.y]?.[r.point!.x] != null)
      .map((r) => ({
        p: r.point!,
        visual: r.cue!.visual,
        color: r.cue!.color || GRADE_COLOR[r.rating.grade],
      })),
  );

  function toPoint(e: PointerEvent): Point | null {
    const svg = e.currentTarget as SVGSVGElement;
    const rect = svg.getBoundingClientRect();
    const scale = span / rect.width;
    const x = Math.round((e.clientX - rect.left) * scale - pad);
    const y = Math.round((e.clientY - rect.top) * scale - pad);
    if (x < 0 || y < 0 || x >= size || y >= size) return null;
    return { x, y };
  }

  function move(e: PointerEvent) {
    hover = ghost ? toPoint(e) : null;
  }

  function click(e: PointerEvent) {
    const p = toPoint(e);
    if (p && ghost && stones[p.y][p.x] == null) onplay(p);
  }
</script>

<div class="wrap">
  <svg
    viewBox={`${-pad} ${-pad} ${span} ${span}`}
    role="grid"
    aria-label="Go board"
    tabindex="0"
    onpointermove={move}
    onpointerleave={() => (hover = null)}
    onpointerup={click}
    class:interactive={ghost !== null}
  >
    <defs>
      <radialGradient id="black-stone" cx="35%" cy="35%" r="65%">
        <stop offset="0%" stop-color="#5a5a5a" />
        <stop offset="100%" stop-color="#0b0b0b" />
      </radialGradient>
      <radialGradient id="white-stone" cx="35%" cy="35%" r="70%">
        <stop offset="0%" stop-color="#ffffff" />
        <stop offset="100%" stop-color="#cfcac0" />
      </radialGradient>
    </defs>

    <rect x={-pad} y={-pad} width={span} height={span} class="wood" rx="0.15" />

    {#if flash}
      {#key flash.key}
        <rect
          x={-pad + 0.08}
          y={-pad + 0.08}
          width={span - 0.16}
          height={span - 0.16}
          rx="0.15"
          class="flash"
          stroke={flash.color}
        />
      {/key}
    {/if}

    {#each Array(size) as _, i (i)}
      <line x1="0" y1={i} x2={size - 1} y2={i} class="grid" />
      <line x1={i} y1="0" x2={i} y2={size - 1} class="grid" />
      <text x={i} y={-0.6} class="label">{cols[i]}</text>
      <text x={i} y={size - 1 + 0.75} class="label">{cols[i]}</text>
      <text x={-0.7} y={i + 0.12} class="label">{size - i}</text>
      <text x={size - 1 + 0.7} y={i + 0.12} class="label">{size - i}</text>
    {/each}

    {#each stars as s (`${s.x},${s.y}`)}
      <circle cx={s.x} cy={s.y} r="0.09" class="star" />
    {/each}

    {#each stones as row, y (y)}
      {#each row as c, x (x)}
        {#if c}
          <circle
            cx={x}
            cy={y}
            r="0.47"
            fill={c === "black" ? "url(#black-stone)" : "url(#white-stone)"}
            class="stone"
          />
        {/if}
      {/each}
    {/each}

    {#each markers as m (`${m.p.x},${m.p.y}`)}
      {#if m.visual === "ring" || m.visual === "flash"}
        <circle
          cx={m.p.x}
          cy={m.p.y}
          r="0.47"
          fill="none"
          stroke={m.color}
          stroke-width="0.08"
        />
      {/if}
      <circle cx={m.p.x} cy={m.p.y} r="0.13" fill={m.color} class="dot" />
    {/each}

    {#if lastMove && stones[lastMove.y][lastMove.x]}
      <circle
        cx={lastMove.x}
        cy={lastMove.y}
        r="0.24"
        fill="none"
        stroke-width="0.05"
        stroke={stones[lastMove.y][lastMove.x] === "black" ? "#fff" : "#000"}
      />
    {/if}

    {#if ghost && hover && stones[hover.y][hover.x] == null}
      <circle
        cx={hover.x}
        cy={hover.y}
        r="0.47"
        fill={ghost === "black" ? "#000" : "#fff"}
        opacity="0.45"
        pointer-events="none"
      />
    {/if}
  </svg>
</div>

<style>
  .wrap {
    width: 100%;
    max-width: min(100%, calc(100vh - 2rem));
    aspect-ratio: 1;
  }
  svg {
    width: 100%;
    height: 100%;
    display: block;
    user-select: none;
    touch-action: none;
  }
  svg.interactive {
    cursor: pointer;
  }
  .wood {
    fill: #dcb35c;
  }
  .grid {
    stroke: #3b2a12;
    stroke-width: 0.03;
  }
  .star {
    fill: #3b2a12;
  }
  .label {
    font-size: 0.32px;
    fill: #5b4320;
    text-anchor: middle;
    font-family: system-ui, sans-serif;
  }
  .stone {
    filter: drop-shadow(0.03px 0.05px 0.03px rgba(0, 0, 0, 0.45));
  }
  .dot {
    stroke: rgba(0, 0, 0, 0.35);
    stroke-width: 0.02;
  }
  .flash {
    fill: none;
    stroke-width: 0.16;
    animation: flash 0.9s ease-out forwards;
  }
  @keyframes flash {
    0% {
      opacity: 1;
    }
    100% {
      opacity: 0;
    }
  }
</style>
