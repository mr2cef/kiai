<script lang="ts">
  import type { Color, Markup, Point, RatedMove } from "../types";
  import grain from "./grain.png";
  import { gradeColor } from "../theme/prefs.svelte";
  import {
    columnLabels,
    starPoints,
    stoneAngle,
    stoneJitter,
  } from "./geometry";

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
    /** Review: moves KataGo looked at; without text they are small dots. */
    candidates?: { point: Point; color: string; text: string; best: boolean }[];
    /** Review: signs, labels and lines of the position. */
    markup?: Markup | null;
    /** Review: where a line starts that is being drawn. */
    from?: Point | null;
    /** Review: every point can be clicked, stones too (drawing). */
    anywhere?: boolean;
    /** Review: only you see this (trying something alone). */
    alone?: boolean;
    /** Review: colored rings, e.g. the grade of the move shown. */
    marks?: { point: Point; color: string }[];
    /** Review: the sign somebody gave to the move shown, e.g. "?!". */
    sign?: { point: Point; text: string; color: string } | null;
    /** Dims the board (e.g. behind the welcome screen). */
    dim?: boolean;
    /** Points the player may not take because of ko (marked, not playable). */
    ko?: Point[];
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
    candidates = [],
    markup = null,
    from = null,
    anywhere = false,
    alone = false,
    marks = [],
    sign = null,
    dim = false,
    ko = [],
  }: Props = $props();

  const isKo = (p: Point) => ko.some((k) => k.x === p.x && k.y === p.y);

  // Unique ids for the SVG defs of this board instance.
  const uid = $props.id();
  const id = (name: string) => `${uid}-${name}`;
  const url = (name: string) => `url(#${id(name)})`;

  /** Signs around the origin. */
  const SIGNS = {
    triangle: "M0,-0.3L0.27,0.17H-0.27Z",
    square: "M-0.22,-0.22h0.44v0.44h-0.44Z",
    circle: "M-0.25,0a0.25,0.25 0 1 0 0.5,0a0.25,0.25 0 1 0 -0.5,0",
    cross: "M-0.2,-0.2l0.4,0.4M0.2,-0.2l-0.4,0.4",
    selected: "M-0.12,-0.12h0.24v0.24h-0.24Z",
  };

  /** Ownership below this is not drawn (neutral / unclear). */
  const OWNERSHIP_MIN = 0.2;
  /** Stone radius in grid units: real stones nearly touch. */
  const R = 0.475;
  /** Width of the grain image and of the flash, in grid units. */
  const GRAIN = 20.1;
  const GLOW = 0.5;
  /** How far a stone's shadow fades out on both sides of its edge. */
  const SOFT = 0.14;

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

  // Coordinates: grid line i sits at i; the margin holds the labels.
  const pad = 1.05;
  let span = $derived(size - 1 + 2 * pad);
  /** Keeps lines and labels the same on screen for every board size. */
  let k = $derived(span / (18 + 2 * pad));
  let hover = $state<Point | null>(null);
  let cols = $derived(columnLabels(size));
  let stars = $derived(starPoints(size));

  /** Markers for rated stones; Rust sends only those still on the board. */
  let markers = $derived(
    ratings
      .filter((r) => r.point && r.cue && r.cue.visual !== "none")
      .map((r) => ({
        p: r.point!,
        visual: r.cue!.visual,
        color: gradeColor(r.rating.grade, r.cue!.color),
      })),
  );

  /** Signs are drawn dark on wood and white stones, light on black ones. */
  const ink = (p: Point) =>
    stones[p.y]?.[p.x] === "black" ? "#f4efe4" : "#1b1207";

  /** The head of an arrow that ends at `to`. */
  function head(from: Point, to: Point): string {
    const a = Math.atan2(to.y - from.y, to.x - from.x);
    const side = (d: number) =>
      `L${to.x - 0.4 * Math.cos(a + d)},${to.y - 0.4 * Math.sin(a + d)}`;
    return `M${to.x},${to.y}${side(0.5)}M${to.x},${to.y}${side(-0.5)}`;
  }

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
    if (!p) return;
    if (anywhere || (ghost && stones[p.y][p.x] == null && !isKo(p))) onplay(p);
  }
</script>

<div class="wrap" class:dim class:alone>
  <svg
    viewBox={`${-pad} ${-pad} ${span} ${span}`}
    role="grid"
    aria-label="Go board"
    tabindex="0"
    onpointermove={move}
    onpointerleave={() => (hover = null)}
    onpointerup={click}
    class:interactive={ghost !== null || anywhere}
  >
    <defs>
      <!-- kaya: warm golden wood with a fine, straight grain -->
      <linearGradient id={id("wood")} x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stop-color="#e6bf80" />
        <stop offset="55%" stop-color="#dcb06c" />
        <stop offset="100%" stop-color="#cf9f5a" />
      </linearGradient>
      <radialGradient id={id("sheen")} cx="38%" cy="30%" r="80%">
        <stop offset="0%" stop-color="#fff6df" stop-opacity="0.28" />
        <stop offset="60%" stop-color="#fff6df" stop-opacity="0" />
        <stop offset="100%" stop-color="#3a220a" stop-opacity="0.16" />
      </radialGradient>

      <!-- slate (black) and clamshell (white) stones -->
      <radialGradient id={id("black")} cx="36%" cy="30%" r="78%">
        <stop offset="0%" stop-color="#5e5d5b" />
        <stop offset="22%" stop-color="#2d2c2b" />
        <stop offset="62%" stop-color="#121211" />
        <stop offset="100%" stop-color="#040404" />
      </radialGradient>
      <radialGradient id={id("white")} cx="36%" cy="30%" r="82%">
        <stop offset="0%" stop-color="#ffffff" />
        <stop offset="45%" stop-color="#f4f0e7" />
        <stop offset="82%" stop-color="#dcd5c6" />
        <stop offset="100%" stop-color="#bfb5a2" />
      </radialGradient>
      <pattern
        id={id("shell")}
        width="0.075"
        height="1"
        patternUnits="userSpaceOnUse"
      >
        <rect width="0.016" height="1" fill="#8a7a5f" opacity="0.06" />
      </pattern>
      <!-- A gradient like the stones, not a blur filter over all shadows:
           WebKit leaves out some of those when stones are added one by one.
           The stops look like a blur over R ± SOFT. -->
      <radialGradient id={id("shadow")}>
        {#each [0.55, 0.46, 0.275, 0.09, 0] as o, i (i)}
          <stop
            offset={(R + SOFT * (i / 2 - 1)) / (R + SOFT)}
            stop-color="#2a1a08"
            stop-opacity={o}
          />
        {/each}
      </radialGradient>
      <!-- The flash along the edge, from outside to inside. No SVG filter
           here either: web views differ in how they draw them. -->
      {#if flash}
        <linearGradient
          id={id("glow")}
          gradientUnits="userSpaceOnUse"
          x1="0"
          y1="0"
          x2="0"
          y2={GLOW}
        >
          {#each [0.49, 0.64, 0.49, 0.22, 0.06, 0] as o, i (i)}
            <stop offset={i / 5} stop-color={flash.color} stop-opacity={o} />
          {/each}
        </linearGradient>
      {/if}
      <clipPath id={id("edge")}>
        <rect x={-pad} y={-pad} width={span} height={span} rx="0.12" />
      </clipPath>
    </defs>

    <rect
      x={-pad}
      y={-pad}
      width={span}
      height={span}
      fill={url("wood")}
      rx="0.12"
    />
    <!-- One image for a 19×19 board; smaller boards show a part of it. -->
    <image
      href={grain}
      x={-pad}
      y={-pad}
      width={Math.max(span, GRAIN)}
      height={Math.max(span, GRAIN)}
      clip-path={url("edge")}
      opacity="0.32"
      pointer-events="none"
    />
    <rect
      x={-pad}
      y={-pad}
      width={span}
      height={span}
      fill={url("sheen")}
      rx="0.12"
    />

    {#if flash}
      {#key flash.key}
        <g class="flash" clip-path={url("edge")} pointer-events="none">
          {#each [0, 90, 180, 270] as turn (turn)}
            <path
              transform={`rotate(${turn} ${(size - 1) / 2} ${(size - 1) / 2}) translate(${-pad} ${-pad})`}
              d={`M0,0H${span}L${span - GLOW},${GLOW}H${GLOW}Z`}
              fill={url("glow")}
            />
          {/each}
        </g>
      {/key}
    {/if}

    <g class="grid" style:--lw={0.03 * k} style:--fw={0.055 * k}>
      {#each Array(size) as _, i (i)}
        <line x1="0" y1={i} x2={size - 1} y2={i} />
        <line x1={i} y1="0" x2={i} y2={size - 1} />
      {/each}
      <rect
        x="0"
        y="0"
        width={size - 1}
        height={size - 1}
        class="frame"
        fill="none"
      />
    </g>
    {#each Array(size) as _, i (i)}
      <text x={i} y={-0.62} class="coord" font-size={0.27 * k ** 0.75}
        >{cols[i]}</text
      >
      <text x={i} y={size - 1 + 0.8} class="coord" font-size={0.27 * k ** 0.75}
        >{cols[i]}</text
      >
      <text x={-0.72} y={i + 0.1} class="coord" font-size={0.27 * k ** 0.75}
        >{size - i}</text
      >
      <text
        x={size - 1 + 0.72}
        y={i + 0.1}
        class="coord"
        font-size={0.27 * k ** 0.75}>{size - i}</text
      >
    {/each}

    {#each stars as s (`${s.x},${s.y}`)}
      <circle cx={s.x} cy={s.y} r={0.085 * k ** 0.5} class="star" />
    {/each}

    {#each territory.filter((t) => !t.dead) as t (`${t.x},${t.y}`)}
      <rect
        x={t.x - 0.2}
        y={t.y - 0.2}
        width="0.4"
        height="0.4"
        rx="0.05"
        fill={t.owner === "black" ? "#16120d" : "#fbf8f1"}
        opacity={0.2 + 0.55 * t.strength}
        pointer-events="none"
      />
    {/each}

    <!-- contact shadows, below all stones -->
    <g pointer-events="none">
      {#each stones as row, y (y)}
        {#each row as c, x (x)}
          {#if c}
            {@const j = stoneJitter(x, y)}
            <circle
              cx={x + j.dx + 0.07}
              cy={y + j.dy + 0.1}
              r={R + SOFT}
              fill={url("shadow")}
            />
          {/if}
        {/each}
      {/each}
    </g>

    {#each stones as row, y (y)}
      {#each row as c, x (x)}
        {#if c}
          {@const j = stoneJitter(x, y)}
          <g
            class="stone"
            transform={`translate(${j.dx.toFixed(3)} ${j.dy.toFixed(3)})`}
          >
            <circle cx={x} cy={y} r={R} fill={url(c)} />
            {#if c === "white"}
              <circle
                cx={x}
                cy={y}
                r={R}
                fill={url("shell")}
                transform={`rotate(${stoneAngle(x, y)} ${x} ${y})`}
              />
              <circle
                cx={x}
                cy={y}
                r={R - 0.01}
                fill="none"
                stroke="#a89c86"
                stroke-width="0.012"
                opacity="0.6"
              />
            {/if}
          </g>
        {/if}
      {/each}
    {/each}

    {#each territory.filter((t) => t.dead) as t (`d${t.x},${t.y}`)}
      <rect
        x={t.x - 0.15}
        y={t.y - 0.15}
        width="0.3"
        height="0.3"
        rx="0.04"
        fill={t.owner === "black" ? "#16120d" : "#fbf8f1"}
        stroke={t.owner === "black" ? "#fbf8f1" : "#16120d"}
        stroke-width="0.025"
        opacity={0.45 + 0.5 * t.strength}
        pointer-events="none"
      />
    {/each}

    {#each marks as m (`m${m.point.x},${m.point.y}`)}
      <circle
        cx={m.point.x}
        cy={m.point.y}
        r={R + 0.02}
        fill="none"
        stroke={m.color}
        stroke-width="0.07"
        pointer-events="none"
      />
    {/each}

    {#each candidates as c (`c${c.point.x},${c.point.y}`)}
      <circle
        cx={c.point.x}
        cy={c.point.y}
        r={c.text ? 0.44 : 0.16}
        fill={c.color}
        opacity={c.text ? 0.94 : 0.65}
        pointer-events="none"
      />
      {#if c.best}
        <circle
          cx={c.point.x}
          cy={c.point.y}
          r="0.46"
          class="best"
          pointer-events="none"
        />
      {/if}
      {#if c.text}
        <text x={c.point.x} y={c.point.y + 0.12} class="candidate"
          >{c.text}</text
        >
      {/if}
    {/each}

    {#each labels as l (`l${l.point.x},${l.point.y}`)}
      {#if !stones[l.point.y]?.[l.point.x]}
        <circle
          cx={l.point.x}
          cy={l.point.y}
          r="0.34"
          class="label-bg"
          fill={url("wood")}
        />
        <text x={l.point.x} y={l.point.y + 0.13} class="var-label"
          >{l.label}</text
        >
      {/if}
    {/each}

    {#each markers as m (`${m.p.x},${m.p.y}`)}
      {#if m.visual === "ring" || m.visual === "flash"}
        <circle
          cx={m.p.x}
          cy={m.p.y}
          r={R + 0.01}
          fill="none"
          stroke={m.color}
          stroke-width="0.065"
        />
      {/if}
      <circle cx={m.p.x} cy={m.p.y} r="0.1" fill={m.color} class="dot" />
    {/each}

    {#if lastMove && stones[lastMove.y][lastMove.x]}
      <circle
        cx={lastMove.x}
        cy={lastMove.y}
        r="0.22"
        fill="none"
        stroke-width="0.04"
        class="last"
        stroke={stones[lastMove.y][lastMove.x] === "black"
          ? "rgba(240,232,215,0.9)"
          : "rgba(20,17,13,0.8)"}
      />
    {/if}

    {#if markup}
      <g pointer-events="none" class="markup">
        {#each [{ ps: markup.blackTerritory, f: "#16120d" }, { ps: markup.whiteTerritory, f: "#fbf8f1" }] as t (t.f)}
          {#each t.ps as p (`${p.x},${p.y}`)}
            <rect
              x={p.x - 0.18}
              y={p.y - 0.18}
              width="0.36"
              height="0.36"
              fill={t.f}
            />
          {/each}
        {/each}
        {#each markup.links as l, i (i)}
          <path
            class="link"
            d={`M${l.from.x},${l.from.y}L${l.to.x},${l.to.y}${l.arrow ? head(l.from, l.to) : ""}`}
          />
        {/each}
        {#each markup.labels as l (`${l.point.x},${l.point.y}`)}
          {#if !stones[l.point.y]?.[l.point.x]}
            <circle cx={l.point.x} cy={l.point.y} r="0.38" fill={url("wood")} />
          {/if}
          {@const s = l.text.length > 2 ? 0.34 : 0.52}
          <text
            x={l.point.x}
            y={l.point.y + s * 0.36}
            font-size={s}
            class="text"
            fill={ink(l.point)}>{l.text}</text
          >
        {/each}
        {#each markup.marks as m (`${m.point.x},${m.point.y}${m.mark}`)}
          <path
            class="sign"
            transform={`translate(${m.point.x} ${m.point.y})`}
            d={SIGNS[m.mark]}
            stroke={ink(m.point)}
          />
        {/each}
      </g>
    {/if}
    {#if sign}
      <g
        transform={`translate(${sign.point.x + 0.36} ${sign.point.y - 0.36})`}
        pointer-events="none"
      >
        <circle r="0.24" fill={sign.color} class="note" />
        <text y="0.12" class="note">{sign.text}</text>
      </g>
    {/if}
    {#if from}
      <circle cx={from.x} cy={from.y} r="0.3" class="link" />
    {/if}

    {#each ko as p (`k${p.x},${p.y}`)}
      <rect
        x={p.x - 0.17}
        y={p.y - 0.17}
        width="0.34"
        height="0.34"
        class="ko"
        pointer-events="none"
      />
    {/each}

    {#if ghost && hover && stones[hover.y][hover.x] == null && !isKo(hover)}
      <circle
        cx={hover.x}
        cy={hover.y}
        r={R}
        fill={url(ghost)}
        opacity="0.5"
        pointer-events="none"
      />
    {/if}
  </svg>
</div>

<style>
  .wrap {
    width: 100%;
    max-width: min(100%, calc(100vh - 5rem));
    aspect-ratio: 1;
    border-radius: 6px;
    box-shadow:
      0 1px 0 rgba(255, 230, 180, 0.25) inset,
      0 2px 3px rgba(0, 0, 0, 0.35),
      0 24px 50px -12px rgba(0, 0, 0, 0.75),
      0 60px 120px -40px rgba(0, 0, 0, 0.6);
    transition: opacity 0.4s var(--ease);
  }
  /* Before a game: the empty board, slightly faded, not a grey slab. */
  .wrap.dim {
    opacity: 0.55;
  }
  .wrap.alone {
    outline: 2px dashed var(--accent);
    outline-offset: 6px;
  }
  svg {
    width: 100%;
    height: 100%;
    display: block;
    user-select: none;
    touch-action: none;
    border-radius: 6px;
  }
  svg:focus {
    outline: none;
  }
  svg.interactive {
    cursor: pointer;
  }
  .grid line {
    stroke: #3a250e;
    stroke-width: var(--lw);
    opacity: 0.78;
  }
  .grid .frame {
    stroke: #3a250e;
    stroke-width: var(--fw);
    opacity: 0.85;
  }
  .star {
    fill: #3a250e;
    opacity: 0.85;
  }
  .coord {
    font-family: var(--font);
    font-weight: 500;
    letter-spacing: 0.01px;
    fill: #4e3517;
    opacity: 0.62;
    text-anchor: middle;
  }
  .stone {
    transform-box: fill-box;
    transform-origin: center;
    animation: place 0.2s var(--ease);
  }
  @keyframes place {
    from {
      opacity: 0.2;
      transform: scale(1.12);
    }
  }
  .candidate {
    font-family: var(--font);
    font-size: 0.33px;
    font-weight: 650;
    fill: #14100a;
    text-anchor: middle;
    pointer-events: none;
  }
  .best {
    fill: none;
    stroke: #14100a;
    stroke-width: 0.05;
  }
  .markup .text {
    font-family: var(--font);
    font-weight: 650;
    text-anchor: middle;
  }
  .sign {
    fill: none;
    stroke-width: 0.075;
    stroke-linejoin: round;
  }
  .link {
    fill: none;
    stroke: #1c5e74;
    stroke-width: 0.1;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  circle.note {
    stroke: #14100a;
    stroke-width: 0.03;
  }
  text.note {
    font-family: var(--font);
    font-size: 0.33px;
    font-weight: 700;
    fill: #14100a;
    text-anchor: middle;
  }
  .label-bg {
    pointer-events: none;
    stroke: rgba(58, 37, 14, 0.55);
    stroke-width: 0.025;
  }
  .var-label {
    font-family: var(--font);
    font-size: 0.36px;
    font-weight: 650;
    fill: #2a1c0c;
    text-anchor: middle;
    pointer-events: none;
  }
  .ko {
    fill: none;
    stroke: #3a250e;
    stroke-width: 0.045;
    opacity: 0.75;
  }
  .dot {
    stroke: rgba(0, 0, 0, 0.35);
    stroke-width: 0.018;
  }
  .flash {
    animation: flash 1.1s ease-out forwards;
  }
  @keyframes flash {
    0% {
      opacity: 0.95;
    }
    100% {
      opacity: 0;
    }
  }
</style>
