<script lang="ts">
  import { onMount } from "svelte";
  import {
    api,
    onEngineInfo,
    onGameEvent,
    pickSgfToOpen,
    pickSoundFile,
  } from "$lib/api";
  import Review from "$lib/review/Review.svelte";
  import Settings from "$lib/settings/Settings.svelte";
  import Setup from "$lib/setup/Setup.svelte";
  import Board from "$lib/board/Board.svelte";
  import {
    GRADE_COLOR,
    GRADE_LABEL,
    formatLoss,
    formatPercent,
  } from "$lib/feedback/grades";
  import {
    configureCustomSounds,
    onAudioError,
    playCue,
    preload,
    setHeartbeat,
  } from "$lib/feedback/sounds";
  import type {
    AppInfo,
    Color,
    EngineInfo,
    FeedbackConfig,
    GameEvent,
    GameState,
    NewGame,
    Point,
    Preset,
    RatedMove,
    ReviewState,
    SetupInfo,
  } from "$lib/types";

  let info = $state<AppInfo | null>(null);
  let engine = $state<EngineInfo | null>(null);
  let game = $state<GameState | null>(null);
  let lastRated = $state<RatedMove | null>(null);
  let error = $state<string | null>(null);
  let flash = $state<{ color: string; key: number } | null>(null);
  let preset = $state<Preset>("coach");
  let feedback = $state<FeedbackConfig | null>(null);
  let settingsOpen = $state(false);
  let setup = $state<SetupInfo | null>(null);
  let setupOpen = $state(false);
  /** The wizard cannot be dismissed on first start or without a model. */
  let setupRequired = $derived(
    !!setup && (setup.firstStart || engine?.status === "setup"),
  );
  let opts = $state<NewGame>({
    size: 9,
    komi: 7.5,
    human: "black",
    visits: 200,
    strength: { type: "full" },
    handicap: 0,
  });
  /** Komi for even games; handicap games use 0.5. */
  const EVEN_KOMI = 7.5;
  const HANDICAP_KOMI = 0.5;
  let mode = $state<"play" | "review">("play");
  let review = $state<ReviewState | null>(null);
  /** "full" or a rank like "10k"; mapped to `opts.strength` on start. */
  let opponent = $state("full");

  const PRESETS: { id: Preset; label: string }[] = [
    { id: "coach", label: "Coach (default)" },
    { id: "full", label: "Full: every move" },
    { id: "minimal", label: "Minimal: only mistakes" },
    { id: "intuition", label: "Intuition: sound only" },
    { id: "silent", label: "Silent" },
  ];

  const DEPTHS = [
    { visits: 50, label: "Fast (50 visits)" },
    { visits: 200, label: "Normal (200 visits)" },
    { visits: 800, label: "Deep (800 visits)" },
  ];

  let ready = $derived(engine?.status === "ready");
  let ghost = $derived<Color | null>(
    game &&
      ready &&
      !game.thinking &&
      !game.result &&
      game.toMove === game.human
      ? game.human
      : null,
  );
  let history = $derived(game ? [...game.ratings].reverse() : []);

  async function openSetup() {
    try {
      setup = await api.setupInfo();
      setupOpen = true;
    } catch (e) {
      showError(e);
    }
  }

  async function setupDone() {
    setupOpen = false;
    try {
      setup = await api.setupInfo();
    } catch (e) {
      showError(e);
    }
  }

  function showError(e: unknown) {
    error = String(e);
    setTimeout(() => {
      if (error === String(e)) error = null;
    }, 5000);
  }

  function handle(e: GameEvent) {
    if (e.type === "state") {
      const { type: _, ...state } = e;
      const before = game?.moveNumber ?? 0;
      game = state;
      setHeartbeat(state.heartbeat);
      if (state.stoneSound?.sound) preload(state.stoneSound.sound);
      if (
        state.stoneSound &&
        state.moveNumber > before &&
        state.lastMove &&
        !state.lastWasPass
      )
        playCue(state.stoneSound);
    } else if (e.type === "moveRated") {
      const { type: _, ...rated } = e;
      lastRated = rated;
      if (rated.cue) {
        playCue(rated.cue);
        if (rated.cue.visual === "flash") {
          flash = { color: rated.cue.color, key: (flash?.key ?? 0) + 1 };
        }
      }
    } else if (e.type === "review") {
      const { type: _, ...r } = e;
      review = r;
    } else if (e.type === "urgent") {
      playCue(e.cue);
    } else if (e.type === "error") {
      showError(e.message);
    }
  }

  onMount(() => {
    onAudioError(showError);
    const unlisten = [onGameEvent(handle), onEngineInfo((i) => (engine = i))];
    api.appInfo().then((i) => (info = i), showError);
    api.engineInfo().then((i) => i && (engine = i), showError);
    api.setupInfo().then((s) => (setup = s), showError);
    api.gameState().then((g) => g && (game = g), showError);
    api.feedbackConfig().then((c) => {
      feedback = c;
      preset = c.preset;
    }, showError);
    configureCustomSounds(api.readSound, showError);

    const keys = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === "z") {
        e.preventDefault();
        undo();
      }
    };
    window.addEventListener("keydown", keys);
    return () => {
      unlisten.forEach((u) => u.then((f) => f()));
      setHeartbeat(null);
      window.removeEventListener("keydown", keys);
    };
  });

  async function newGame() {
    lastRated = null;
    try {
      opts.strength =
        opponent === "full"
          ? { type: "full" }
          : { type: "rank", rank: opponent };
      opts.komi = opts.handicap >= 2 ? HANDICAP_KOMI : EVEN_KOMI;
      game = await api.newGame($state.snapshot(opts));
    } catch (e) {
      showError(e);
    }
  }

  function enterReview(r: ReviewState) {
    review = r;
    mode = "review";
    setHeartbeat(null);
  }

  async function reviewThisGame() {
    try {
      enterReview(await api.reviewCurrentGame(opts.visits));
    } catch (e) {
      showError(e);
    }
  }

  async function openSgf() {
    const path = await pickSgfToOpen();
    if (!path) return;
    try {
      const { review: r, games } = await api.reviewOpen(path, opts.visits);
      enterReview(r);
      if (games > 1)
        showError(`The file holds ${games} games; showing the first.`);
    } catch (e) {
      showError(e);
    }
  }

  async function leaveReview() {
    mode = "play";
    await api.reviewClose().catch(showError);
    review = null;
    if (game) setHeartbeat(game.heartbeat);
  }

  const play = (p: Point) => api.play(p).catch(showError);
  const pass = () => api.pass().catch(showError);
  async function undo() {
    if (!game) return;
    lastRated = null;
    await api.undo().catch(showError);
  }
  const resign = () => api.resign().catch(showError);

  async function changePreset() {
    try {
      feedback = await api.setFeedbackPreset(preset);
      preset = feedback.preset;
    } catch (e) {
      showError(e);
    }
  }

  function settingsSaved(c: FeedbackConfig) {
    feedback = c;
    preset = c.preset;
    settingsOpen = false;
  }

  function resultText(g: GameState): string {
    const r = g.result!;
    const name = (c: Color) => (c === g.human ? "You" : "KataGo");
    if (r.type === "resign") return `${name(r.winner)} won by resignation`;
    if (!r.winner) return "Draw";
    return `${name(r.winner)} won by ${r.margin} points`;
  }

  function status(g: GameState): string {
    if (g.result) return resultText(g);
    if (g.thinking) return "KataGo is thinking…";
    if (g.toMove === g.human)
      return g.lastWasPass ? "KataGo passed. Your turn" : "Your turn";
    return "…";
  }
</script>

<main>
  {#if mode === "review" && review}
    <Review
      {review}
      onupdate={(r) => (review = r)}
      onerror={showError}
      onclose={leaveReview}
    />
    {#if error}<p class="notice bad toast review-toast">{error}</p>{/if}
  {:else}
    <section class="board">
      {#if game}
        <Board
          size={game.size}
          stones={game.stones}
          lastMove={game.lastMove}
          ratings={game.ratings}
          {ghost}
          {flash}
          onplay={play}
        />
      {:else}
        <div class="welcome">
          <h1>気合 Kiai</h1>
          <p class="tagline">Feel every move.</p>
          <p>Start a game on the right.</p>
        </div>
      {/if}
    </section>

    <aside>
      <header>
        <strong>Kiai</strong>
        {#if info}<span class="muted">v{info.version}</span>{/if}
        <span class="engine {engine?.status ?? 'starting'}">
          {engine?.status === "ready"
            ? "KataGo ready"
            : engine?.status === "error"
              ? "KataGo error"
              : engine?.status === "setup"
                ? "KataGo needs setup"
                : "KataGo starting…"}
        </span>
      </header>

      {#if engine?.status !== "ready" && engine?.message}
        <p class="notice" class:bad={engine.status === "error"}>
          {engine.message}
        </p>
      {/if}
      {#if info?.feedbackErrors.length}
        <p class="notice bad">
          feedback.toml has errors, using defaults: {info.feedbackErrors.join(
            "; ",
          )}
        </p>
      {/if}

      {#if game}
        <div class="status">
          {status(game)}
          <span class="muted"
            >· move {game.moveNumber} · captures ● {game.capturesBlack} ○ {game.capturesWhite}</span
          >
        </div>

        {#if lastRated}
          {@const r = lastRated.rating}
          <div
            class="rating"
            style:border-color={lastRated.cue?.color ?? GRADE_COLOR[r.grade]}
          >
            <div
              class="grade"
              style:color={lastRated.cue?.color ?? GRADE_COLOR[r.grade]}
            >
              {GRADE_LABEL[r.grade]}
              {#if r.confidence === "provisional"}<span class="muted">~</span
                >{/if}
            </div>
            <div class="detail">
              <span>{r.move}</span>
              <span>{formatLoss(r.pointLoss)} pts</span>
              {#if r.best && r.best.toUpperCase() !== r.move.toUpperCase()}
                <span class="muted">best: {r.best}</span>
              {/if}
            </div>
            {#if r.wasUrgent}<div class="muted">
                Urgent position: one move was clearly best.
              </div>{/if}
            {#if lastRated.undone}<div class="undone">
                Taken back. Try again!
              </div>{/if}
          </div>
        {/if}

        {#if game.winrate != null}
          <div class="winrate" title="Your win probability">
            <div class="bar" style:width={formatPercent(game.winrate)}></div>
            <span
              >You: {formatPercent(game.winrate)} · lead {game.scoreLead! >= 0
                ? "+"
                : ""}{game.scoreLead!.toFixed(1)}</span
            >
          </div>
        {/if}

        <div class="actions">
          <button onclick={pass} disabled={!ghost}>Pass</button>
          <button onclick={undo} disabled={game.moveNumber === 0}>Undo</button>
          <button onclick={resign} disabled={!!game.result}>Resign</button>
        </div>

        {#if history.length}
          <ol class="history">
            {#each history as h (h.moveNumber)}
              <li>
                <span class="n">{h.moveNumber}.</span>
                <span>{h.rating.move}</span>
                <span style:color={GRADE_COLOR[h.rating.grade]}
                  >{GRADE_LABEL[h.rating.grade]}</span
                >
                <span class="muted">{formatLoss(h.rating.pointLoss)}</span>
              </li>
            {/each}
          </ol>
        {/if}
      {/if}

      <details open={!game}>
        <summary>New game</summary>
        <label
          >Board
          <select bind:value={opts.size}>
            {#each info?.boardSizes ?? [9, 13, 19] as s (s)}
              <option value={s}>{s}×{s}</option>
            {/each}
          </select>
        </label>
        <label
          >You play
          <select bind:value={opts.human}>
            <option value="black">Black</option>
            <option value="white">White</option>
          </select>
        </label>
        <label
          >Handicap
          <select bind:value={opts.handicap}>
            <option value={0}>None (komi {EVEN_KOMI})</option>
            {#each [2, 3, 4, 5, 6, 7, 8, 9] as h (h)}
              <option value={h}>{h} stones (komi {HANDICAP_KOMI})</option>
            {/each}
          </select>
        </label>
        <label
          >Opponent
          <select bind:value={opponent}>
            {#each info?.aiLevels ?? [] as r (r)}
              <option value={r}>About {r}</option>
            {/each}
            <option value="full">Full strength</option>
          </select>
        </label>
        <label
          >Analysis
          <select bind:value={opts.visits}>
            {#each DEPTHS as s (s.visits)}
              <option value={s.visits}>{s.label}</option>
            {/each}
          </select>
        </label>
        <button class="primary" onclick={newGame} disabled={!ready}
          >Start</button
        >
      </details>

      <label class="preset"
        >Feedback
        <select bind:value={preset} onchange={changePreset}>
          {#each PRESETS as p (p.id)}
            <option value={p.id}>{p.label}</option>
          {/each}
          {#if preset === "custom"}<option value="custom">Custom</option>{/if}
        </select>
      </label>

      <button onclick={() => (settingsOpen = true)} disabled={!feedback}
        >⚙ Feedback settings</button
      >
      <button onclick={openSetup}>⚙ Engine</button>

      <div class="row">
        <button onclick={reviewThisGame} disabled={!game || !ready}
          >Review this game</button
        >
        <button onclick={openSgf} disabled={!ready}>Open SGF…</button>
      </div>

      {#if error}<p class="notice bad toast">{error}</p>{/if}
    </aside>
  {/if}
  {#if setup && (setupRequired || setupOpen)}
    <Setup
      info={setup}
      {engine}
      ondone={setupDone}
      onclose={setupRequired ? null : () => (setupOpen = false)}
    />
  {/if}
  {#if settingsOpen && feedback}
    <Settings
      config={feedback}
      onsaved={settingsSaved}
      onclose={() => (settingsOpen = false)}
      onpickfile={pickSoundFile}
      sounds={info?.sounds ?? []}
      aliases={info?.soundAliases ?? {}}
    />
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
    background: #1e1b18;
    color: #f3ead8;
  }
  main {
    height: 100vh;
    display: grid;
    grid-template-columns: 1fr 320px;
  }
  .board {
    display: grid;
    place-items: center;
    padding: 1rem;
    min-width: 0;
  }
  .welcome {
    text-align: center;
  }
  .welcome h1 {
    font-size: 3rem;
    margin: 0;
  }
  .tagline {
    color: #d9a441;
  }
  aside {
    background: #26221e;
    padding: 1rem;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
    border-left: 1px solid #3a342d;
  }
  header {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
  }
  .engine {
    margin-left: auto;
    font-size: 0.8rem;
  }
  .engine.ready {
    color: #2ecc71;
  }
  .engine.error {
    color: #e74c3c;
  }
  .engine.starting {
    color: #f1c40f;
  }
  .muted {
    color: #a59a88;
    font-size: 0.85rem;
  }
  .notice {
    font-size: 0.85rem;
    background: #3a342d;
    padding: 0.5rem;
    border-radius: 6px;
    white-space: pre-wrap;
    margin: 0;
  }
  .notice.bad {
    background: #5a2620;
  }
  .toast {
    position: sticky;
    bottom: 0;
  }
  .review-toast {
    position: fixed;
    left: 1rem;
    bottom: 1rem;
    max-width: 40vw;
    z-index: 5;
  }
  .row {
    display: flex;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .status {
    font-weight: 600;
  }
  .rating {
    border: 2px solid;
    border-radius: 8px;
    padding: 0.6rem 0.8rem;
  }
  .grade {
    font-size: 1.5rem;
    font-weight: 700;
  }
  .detail {
    display: flex;
    gap: 0.8rem;
  }
  .undone {
    color: #f1c40f;
    font-weight: 600;
  }
  .winrate {
    position: relative;
    background: #3a342d;
    border-radius: 6px;
    height: 1.6rem;
    overflow: hidden;
  }
  .winrate .bar {
    position: absolute;
    inset: 0 auto 0 0;
    background: #4a6b3a;
    transition: width 0.4s;
  }
  .winrate span {
    position: relative;
    padding: 0 0.5rem;
    line-height: 1.6rem;
    font-size: 0.85rem;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
  }
  button {
    flex: 1;
    padding: 0.45rem;
    background: #3a342d;
    color: inherit;
    border: 1px solid #554c42;
    border-radius: 6px;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  button.primary {
    background: #d9a441;
    color: #1e1b18;
    font-weight: 700;
    width: 100%;
    margin-top: 0.4rem;
  }
  .history {
    list-style: none;
    padding: 0;
    margin: 0;
    max-height: 30vh;
    overflow-y: auto;
    font-size: 0.85rem;
  }
  .history li {
    display: grid;
    grid-template-columns: 2.5rem 3rem 1fr auto;
    gap: 0.4rem;
    padding: 0.15rem 0;
  }
  .n {
    color: #a59a88;
  }
  details {
    background: #2e2924;
    border-radius: 8px;
    padding: 0.6rem;
  }
  summary {
    cursor: pointer;
    font-weight: 600;
  }
  label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 0.4rem;
    font-size: 0.9rem;
    gap: 0.5rem;
  }
  select {
    background: #3a342d;
    color: inherit;
    border: 1px solid #554c42;
    border-radius: 4px;
    padding: 0.2rem;
  }
</style>
