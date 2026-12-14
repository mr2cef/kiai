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
    /** Review: ownership per point (row-major, +1 Black … −1 White). */
    ownership?: number[] | null;
    /** Review: letters on the points of existing variations. */
    labels?: { point: Point; label: string }[];
    /** Review: KataGo's suggested move. */
    hint?: Point | null;
    /** Review: colored rings, e.g. the grade of the move shown. */
    marks?: { point: Point; color: string }[];
  };

  let {
    size,
    stones,
    lastMove,
    ratings,
    ghost,
    flash,
    onplay,
    ownership = null,
    labels = [],
    hint = null,
    marks = [],
  }: Props = $props();

  /** Ownership below this is not drawn (neutral / unclear). */
  const OWNERSHIP_MIN = 0.2;

  /** Territory squares on empty points, and markers on dead stones. */
  let territory = $derived(
    !ownership
      ? []
      : ownership.flatMap((v, i) => {
          const x = i % size;
          const y = Math.floor(i / size);
          const stone = stones[y]?.[x] ?? null;
          if (Math.abs(v) < OWNERSHIP_MIN) return [];
          const owner = v > 0 ? "black" : "white";
          // A stone in the opponent's area is (probably) dead.
          if (stone && stone === owner) return [];
          return [{ x, y, owner, strength: Math.abs(v), dead: !!stone }];
        }),
  );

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

    {#each territory.filter((t) => !t.dead) as t (`${t.x},${t.y}`)}
      <rect
        x={t.x - 0.22}
        y={t.y - 0.22}
        width="0.44"
        height="0.44"
        fill={t.owner === "black" ? "#000" : "#fff"}
        opacity={0.25 + 0.55 * t.strength}
        pointer-events="none"
      />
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

    {#each territory.filter((t) => t.dead) as t (`d${t.x},${t.y}`)}
      <rect
        x={t.x - 0.16}
        y={t.y - 0.16}
        width="0.32"
        height="0.32"
        fill={t.owner === "black" ? "#000" : "#fff"}
        stroke={t.owner === "black" ? "#fff" : "#000"}
        stroke-width="0.03"
        opacity={0.4 + 0.5 * t.strength}
        pointer-events="none"
      />
    {/each}

    {#each marks as m (`m${m.point.x},${m.point.y}`)}
      <circle
        cx={m.point.x}
        cy={m.point.y}
        r="0.5"
        fill="none"
        stroke={m.color}
        stroke-width="0.1"
        pointer-events="none"
      />
    {/each}

    {#if hint && !stones[hint.y]?.[hint.x]}
      <circle
        cx={hint.x}
        cy={hint.y}
        r="0.4"
        class="hint"
        pointer-events="none"
      />
    {/if}

    {#each labels as l (`l${l.point.x},${l.point.y}`)}
      {#if !stones[l.point.y]?.[l.point.x]}
        <circle cx={l.point.x} cy={l.point.y} r="0.36" class="label-bg" />
        <text x={l.point.x} y={l.point.y + 0.14} class="var-label"
          >{l.label}</text
        >
      {/if}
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
  .hint {
    fill: rgba(63, 182, 255, 0.35);
    stroke: #3fb6ff;
    stroke-width: 0.06;
  }
  .label-bg {
    fill: #dcb35c;
    pointer-events: none;
  }
  .var-label {
    font-size: 0.42px;
    font-weight: 700;
    fill: #1d3557;
    text-anchor: middle;
    font-family: system-ui, sans-serif;
    pointer-events: none;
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
