<script lang="ts">
  // The review: the board and all tools beside it. All logic lives in Rust;
  // this renders `ReviewState` and sends changes.
  import { onMount, type Snippet } from "svelte";
  import { api } from "../api";
  import Board from "../board/Board.svelte";
  import { gradeColor, prefs } from "../theme/prefs.svelte";
  import type {
    Action,
    Change,
    Move,
    Point,
    ReviewSource,
    ReviewState,
  } from "../types";
  import { isTyping } from "../ui/shortcuts";
  import BoardTools from "./BoardTools.svelte";
  import Friends from "./Friends.svelte";
  import KataGo from "./KataGo.svelte";
  import MoveNotes from "./MoveNotes.svelte";
  import Moves from "./Moves.svelte";
  import { findStop, shortLoss, step, variationLabels, type Stop } from "./nav";
  import { signOf } from "./notes";
  import { writer } from "./together";
  import { clicked, isLine, type Tool } from "./tools";

  type Props = {
    review: ReviewState;
    onerror: (e: unknown) => void;
    /** A dialog is open over the review: its keys stay quiet. */
    paused?: boolean;
    /** The bar on top of the side panel, shared with the play screen. */
    bar: Snippet;
    onsave: () => void;
    ondialog: (d: "open" | "together" | "info" | "number" | "find") => void;
    /** Opens a copy that starts with the position on the screen. */
    onhere: () => void;
    /** Name of the open SGF file, also while the game is shown. */
    file: string | null;
    hasGame: boolean;
    /** The game on the play screen is not over. */
    running: boolean;
    /** Shows another review. */
    onsource: (s: ReviewSource) => void;
  };
  let {
    review,
    onerror,
    paused = false,
    bar,
    onsave,
    ondialog,
    onhere,
    file,
    hasGame,
    running,
    onsource,
  }: Props = $props();

  let tool = $state<Tool>("play");
  let text = $state("");
  /** Where the line being drawn starts, and in which position. */
  let start = $state<{ node: number; point: Point } | null>(null);
  let stop = $state<Stop>("mistake");

  let node = $derived(review.nodes[review.cursor]);
  let playing = $derived(tool === "play");
  let from = $derived(start?.node === review.cursor ? start.point : null);
  let hidden = $derived(
    !!review.shared?.connected && !review.shared.showAnalysis,
  );
  /** Signs hide KataGo's moves: they would cover each other. */
  let candidates = $derived(
    playing && prefs.showCandidates
      ? review.candidates.map((c) => ({
          point: c.point,
          color: gradeColor(c.grade),
          text: c.uncertain
            ? ""
            : shortLoss(c.pointLoss, c.winrateLoss, prefs.unit),
          best: c.best,
        }))
      : [],
  );
  let variations = $derived(variationLabels(review.nodes, review.cursor));
  let labels = $derived(
    playing && variations.length > 1
      ? variations
          .filter((v) => v.point)
          .map((v) => ({ point: v.point as Point, label: v.label }))
      : [],
  );
  let marks = $derived(
    playing && node.rating && node.point
      ? [{ point: node.point, color: gradeColor(node.rating.grade) }]
      : [],
  );
  let sign = $derived.by(() => {
    const s = signOf(node);
    return s && node.point
      ? { point: node.point, text: s.sign, color: gradeColor(s.like) }
      : null;
  });
  let drawn = $derived(
    Object.values(review.markup).some((list) => list.length > 0),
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
  let sources = $derived(
    (
      [
        { id: "game", label: "This game", there: hasGame },
        {
          id: "file",
          label:
            file ??
            (review.sharing === "file" ? "With friends" : "Game record"),
          there: review.hasFile,
        },
      ] as { id: ReviewSource; label: string; there: boolean }[]
    ).filter((s) => s.there || s.id === review.source),
  );

  /** The new state comes as an event. */
  const run = (p: Promise<void>) => p.catch(onerror);
  const act = (a: Action) => run(api.reviewAct(a));

  const goto = (node: number) => act({ type: "goto", node });
  const change = (c: Change) => act({ type: "change", change: c });
  const play = (move: Move) => act({ type: "play", node: review.cursor, move });
  const undo = () => review.canUndo && act({ type: "undo" });
  const redo = () => review.canRedo && act({ type: "redo" });

  function click(point: Point) {
    if (playing) return play({ type: "play", point });
    const c = clicked(tool, review, point, text, from);
    start = isLine(tool) && !from ? { node: review.cursor, point } : null;
    if (c) change(c);
    else if (tool === "text") onerror("Type your text first.");
  }

  function pick(t: Tool) {
    tool = t;
    start = null;
  }

  function move(dir: number) {
    const next = step(review.line, review.cursor, dir);
    if (next !== review.cursor) goto(next);
  }

  /** Moves go by on their own until the end of the line. */
  const AUTO_MS = 1500;
  let auto = $state(false);
  let cursor = $derived(review.cursor);
  let atEnd = $derived(review.line[review.line.length - 1] === review.cursor);
  $effect(() => {
    if (!auto || paused) return;
    void cursor; // each position is shown for the full time
    if (atEnd) {
      auto = false;
      return;
    }
    const timer = setTimeout(() => move(1), AUTO_MS);
    return () => clearTimeout(timer);
  });

  /** Why the whole record cannot be turned. */
  let fixed = $derived(
    review.shared?.connected
      ? "Not while you review with friends"
      : review.source === "game"
        ? "The game you play stays as it is. Start here opens a copy"
        : null,
  );

  function jump(dir: 1 | -1) {
    const id = findStop(
      review.nodes,
      review.line,
      review.cursor,
      dir,
      stop,
      review.human,
    );
    if (id !== null) goto(id);
  }

  /** What was copied here last; text from elsewhere comes with Ctrl V. */
  let copied = $state<string | null>(null);

  async function copy() {
    try {
      copied = await api.reviewCopy(review.cursor);
      await navigator.clipboard.writeText(copied);
    } catch (e) {
      onerror(e);
    }
  }

  const paste = (sgf: string) =>
    change({ type: "paste", node: review.cursor, text: sgf });

  onMount(() => {
    const keys = (e: KeyboardEvent) => {
      if (paused || e.defaultPrevented || isTyping(e) || e.altKey) return;
      if (e.ctrlKey || e.metaKey) {
        const key = e.key.toLowerCase();
        if (key === "f") {
          e.preventDefault();
          return ondialog("find");
        }
        if (key !== "z" && key !== "y") return;
        e.preventDefault();
        if (key === "y" || e.shiftKey) redo();
        else undo();
        return;
      }
      const k: Record<string, () => void> = {
        ArrowLeft: () => move(-1),
        ArrowRight: () => move(1),
        Home: () => goto(review.line[0]),
        End: () => goto(review.line[review.line.length - 1]),
        PageUp: () => move(-10),
        PageDown: () => move(10),
        ArrowUp: () => jump(-1),
        ArrowDown: () => jump(1),
        p: () => play({ type: "pass" }),
      };
      if (k[e.key]) {
        e.preventDefault();
        k[e.key]();
      }
    };
    const pasted = (e: ClipboardEvent) => {
      const target = e.target as HTMLElement | null;
      const sgf = e.clipboardData?.getData("text/plain");
      if (paused || !sgf || target?.closest?.("input, textarea")) return;
      e.preventDefault();
      paste(sgf);
    };
    window.addEventListener("keydown", keys);
    window.addEventListener("paste", pasted);
    return () => {
      window.removeEventListener("keydown", keys);
      window.removeEventListener("paste", pasted);
    };
  });
</script>

<section class="stage">
  <Board
    size={review.info.size}
    stones={review.stones}
    lastMove={review.lastMove}
    ratings={[]}
    ghost={playing
      ? review.toMove
      : tool === "black" || tool === "white"
        ? tool
        : null}
    flash={null}
    onplay={click}
    ownership={playing && prefs.showTerritory ? review.ownership : null}
    markup={review.markup}
    anywhere={!playing}
    alone={review.shared?.alone}
    {candidates}
    {from}
    {labels}
    {marks}
    {sign}
  />
</section>

<aside class="side">
  {@render bar()}

  <div class="head">
    <div>
      <div class="title">
        <h2 {title}>{title}</h2>
        <button class="quiet mini" onclick={() => ondialog("info")}
          >Game info…</button
        >
      </div>
      <p class="faint small" title={meta}>{meta}</p>
    </div>
    {#if review.games.length > 1}
      <select
        aria-label="Game in this file"
        value={review.gameIndex}
        onchange={(e) => run(api.reviewShowGame(+e.currentTarget.value))}
      >
        {#each review.games as g, i (i)}
          <option value={i}>{i + 1} of {review.games.length} · {g}</option>
        {/each}
      </select>
    {/if}
    <div class="files">
      <button class="mini" onclick={() => ondialog("open")}>Open…</button>
      <button class="mini" onclick={onsave} title="Save as SGF (Ctrl S)"
        >Save…</button
      >
      <button class="mini" onclick={() => ondialog("together")}
        >{review.shared?.connected
          ? `Together · ${review.shared.people.length}`
          : "Together…"}</button
      >
    </div>
    {#if sources.length > 1}
      <div class="segmented" role="group" aria-label="What to review">
        {#each sources as s (s.id)}
          <button
            aria-pressed={review.source === s.id}
            title={s.label}
            onclick={() => onsource(s.id)}><span>{s.label}</span></button
          >
        {/each}
      </div>
    {/if}
    {#if running && review.source === "game"}
      <p class="faint small">Your game is still running, in Play.</p>
    {/if}
  </div>

  {#if review.shared}
    <Friends
      shared={review.shared}
      {node}
      onalone={(on, share) => run(api.reviewAlone(on, share))}
      onleave={() => run(api.reviewLeave())}
    />
  {:else if review.sharing}
    <p class="faint small">
      Your friends are looking at another review.
      <button
        class="quiet mini"
        onclick={() => review.sharing && onsource(review.sharing)}
        >Go there</button
      >
    </p>
  {/if}

  <BoardTools
    {tool}
    bind:text
    {from}
    canUndo={review.canUndo}
    canRedo={review.canRedo}
    {drawn}
    toMove={review.toMove}
    ontomove={() =>
      change({
        type: "toMove",
        node: review.cursor,
        color: review.toMove === "black" ? "white" : "black",
      })}
    {fixed}
    onturn={(how) => change({ type: "transform", how })}
    ontool={pick}
    onundo={undo}
    onredo={redo}
    onclear={() => change({ type: "clearMarkup", node: review.cursor })}
  />
  <Moves
    {review}
    bind:stop
    ongoto={goto}
    onstep={move}
    onstop={jump}
    onnumber={() => ondialog("number")}
    {auto}
    onauto={() => (auto = !auto)}
    onfind={() => ondialog("find")}
    {onhere}
    onothers={() => change({ type: "deleteOthers", node: review.cursor })}
    onpromote={() => change({ type: "makeMain", node: review.cursor })}
    onup={(n, index) => change({ type: "reorder", node: n, index })}
    oncopy={copy}
    canPaste={!!copied}
    onpaste={() => copied && paste(copied)}
    ondelete={() => change({ type: "delete", node: review.cursor })}
  />
  <MoveNotes
    {node}
    writer={writer(review.shared, node.id)}
    onchange={change}
    onwriting={(n) => review.shared && act({ type: "writing", node: n })}
  />
  {#if hidden}
    <p class="faint small hidden">
      The host has hidden KataGo's opinion. Think for yourselves first.
    </p>
  {:else}
    <KataGo {review} ongoto={goto} />
  {/if}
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
    gap: 12px;
    min-height: 0;
    padding: 12px 20px 0;
    overflow: hidden auto;
    background: var(--surface);
    border-left: 1px solid var(--line);
  }
  /* The panel scrolls; its parts keep their height. */
  .side > :global(*) {
    flex-shrink: 0;
  }
  .head {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title h2 {
    flex: 1;
    font-size: var(--fs-md);
  }
  .title h2,
  .head p {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .files {
    display: grid;
    grid-template-columns: 1fr 1fr 1.5fr;
    gap: 6px;
  }
  select {
    min-width: 0;
    height: 30px;
    font-size: var(--fs-sm);
  }
  .segmented {
    display: flex;
  }
  .segmented button {
    min-width: 0;
  }
  .segmented span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hidden {
    padding: 12px 0;
    border-top: 1px solid var(--line);
  }
  /* Shared by the parts of the panel. */
  .side :global(.part) {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .side :global(.part-head) {
    display: flex;
    align-items: center;
    height: 26px;
  }
  .side :global(.part-head h3) {
    flex: 1;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .side :global(button.mini) {
    height: 28px;
    padding: 0 8px;
    font-size: var(--fs-sm);
    gap: 6px;
  }
  .side :global(button.icon.mini) {
    width: 30px;
    padding: 0;
  }
  .side :global(button.pick[aria-pressed="true"]) {
    color: var(--accent);
    background: var(--accent-soft);
    border-color: var(--accent);
  }
</style>
