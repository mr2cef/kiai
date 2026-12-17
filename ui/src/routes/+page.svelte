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
  import NewGameForm from "$lib/play/NewGame.svelte";
  import { opponentTag } from "$lib/play/opponent";
  import Icon from "$lib/ui/Icon.svelte";
  import Logo from "$lib/ui/Logo.svelte";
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
  import { SOUND_SETS } from "$lib/settings/soundList";
  import SoundMenu from "$lib/settings/SoundMenu.svelte";

  let info = $state<AppInfo | null>(null);
  let engine = $state<EngineInfo | null>(null);
  let game = $state<GameState | null>(null);
  let lastRated = $state<RatedMove | null>(null);
  let error = $state<string | null>(null);
  let flash = $state<{ color: string; key: number } | null>(null);
  let preset = $state<Preset>("coach");
  let feedback = $state<FeedbackConfig | null>(null);
  let settingsOpen = $state(false);
  let soundOpen = $state(false);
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

  /** The opponent of the game on the board (null: unknown, e.g. reload). */
  let playing = $state<string | null>(null);
  let newGameOpen = $state(false);

  const PRESETS: { id: Preset; label: string }[] = [
    { id: "coach", label: "Coach" },
    { id: "full", label: "Full" },
    { id: "minimal", label: "Minimal" },
    { id: "intuition", label: "Intuition" },
    { id: "silent", label: "Silent" },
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
        playCue(state.stoneSound, 1);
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
      playing = opponent;
      newGameOpen = false;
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
    if (g.counting) return "KataGo is counting";
    if (g.result) return resultText(g);
    if (g.thinking) return "KataGo is thinking";
    if (g.toMove === g.human)
      return g.lastWasPass ? "KataGo passed · your move" : "Your move";
    return "KataGo to move";
  }

  function engineText(e: EngineInfo | null): string {
    switch (e?.status) {
      case "ready":
        return "KataGo ready";
      case "error":
        return "KataGo error";
      case "setup":
        return "Needs setup";
      default:
        return "Starting KataGo";
    }
  }

  const other = (c: Color): Color => (c === "black" ? "white" : "black");
</script>

<main>
  {#if mode === "review" && review}
    <Review
      {review}
      onupdate={(r) => (review = r)}
      onerror={showError}
      onclose={leaveReview}
    />
  {:else}
    <section class="stage">
      {#if game}
        <Board
          size={game.size}
          stones={game.stones}
          lastMove={game.lastMove}
          ratings={game.ratings}
          {ghost}
          {flash}
          onplay={play}
          ko={game.ko}
          ownership={game.ownership}
        />
      {:else}
        <Board
          size={opts.size}
          stones={Array.from({ length: opts.size }, () =>
            Array(opts.size).fill(null),
          )}
          lastMove={null}
          ratings={[]}
          ghost={null}
          flash={null}
          onplay={() => {}}
          dim
        />
        <div class="welcome">
          <span class="mark"><Logo size={64} /></span>
          <h1>Kiai</h1>
          <p>Feel every move.</p>
        </div>
      {/if}
    </section>

    <aside class="panel">
      <header class="brand">
        <span class="logo"><Logo size={22} /></span>
        <span class="word">Kiai</span>
        <span
          class="engine {engine?.status ?? 'starting'}"
          title={engine?.message ?? ""}
        >
          <i></i>{engineText(engine)}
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
        <section class="players">
          {#each ["black", "white"] as const as c (c)}
            {@const human = c === game.human}
            <div
              class="player"
              class:active={!game.result && game.toMove === c}
            >
              <span class="stone {c}"></span>
              <span class="who">
                {human ? "You" : "KataGo"}
                {#if !human && opponentTag(playing)}
                  <span class="faint tag">{opponentTag(playing)}</span>
                {/if}
              </span>
              <span class="faint caps num" title="Prisoners">
                {c === "black" ? game.capturesBlack : game.capturesWhite}
                captured
              </span>
            </div>
          {/each}
        </section>

        {#if game.winrate != null}
          {@const black =
            game.human === "black" ? game.winrate : 1 - game.winrate}
          <section class="balance" title="Win chance">
            <div class="bar">
              <span class="b" style:width={formatPercent(black)}></span>
              <span class="tick"></span>
            </div>
            <div class="legend">
              <span>You <b class="num">{formatPercent(game.winrate)}</b></span>
              <span class="faint num"
                >lead {game.scoreLead! >= 0 ? "+" : ""}{game.scoreLead!.toFixed(
                  1,
                )}</span
              >
            </div>
          </section>
        {/if}

        <section class="status" class:over={!!game.result}>
          {#if game.thinking || game.counting}<span class="pulse"></span>{/if}
          {status(game)}
          <span class="faint num move">Move {game.moveNumber}</span>
        </section>

        <section class="verdict">
          {#if lastRated}
            {@const r = lastRated.rating}
            {@const color = lastRated.cue?.color ?? GRADE_COLOR[r.grade]}
            {#key lastRated.moveNumber}
              <div class="card" style:--accent={color}>
                <span class="eyebrow">Last move · {r.move}</span>
                <div class="grade" style:color>
                  {GRADE_LABEL[r.grade]}
                  {#if r.confidence === "provisional"}
                    <span class="refining">refining</span>
                  {/if}
                </div>
                <div class="detail">
                  <span class="num">
                    {r.pointLoss < 0.05
                      ? "No points lost"
                      : `${formatLoss(r.pointLoss)} points`}
                  </span>
                  {#if r.best && r.best.toUpperCase() !== r.move.toUpperCase()}
                    <span class="faint">KataGo: {r.best}</span>
                  {/if}
                </div>
                {#if r.wasUrgent}<p class="note">
                    Urgent position: one move was clearly best.
                  </p>{/if}
                {#if lastRated.undone}<p class="note warn">
                    Taken back. Try again.
                  </p>{/if}
              </div>
            {/key}
          {:else}
            <div class="card empty">
              <span class="eyebrow">Feedback</span>
              <p class="faint">Each of your moves is rated here.</p>
            </div>
          {/if}
        </section>

        <div class="actions">
          <button onclick={pass} disabled={!ghost}>
            <Icon name="pass" size={15} /> Pass
          </button>
          <button onclick={undo} disabled={game.moveNumber === 0}>
            <Icon name="undo" size={15} /> Undo
          </button>
          <button onclick={resign} disabled={!!game.result}>
            <Icon name="flag" size={15} /> Resign
          </button>
        </div>

        <section class="moves">
          <span class="eyebrow">Moves</span>
          {#if history.length}
            <ol>
              {#each history as h (h.moveNumber)}
                <li>
                  <span class="faint num">{h.moveNumber}</span>
                  <span class="num">{h.rating.move}</span>
                  <span class="g">
                    <i style:background={GRADE_COLOR[h.rating.grade]}></i>
                    {GRADE_LABEL[h.rating.grade]}
                  </span>
                  <span class="faint num">{formatLoss(h.rating.pointLoss)}</span
                  >
                </li>
              {/each}
            </ol>
          {:else}
            <p class="faint small">No rated moves yet.</p>
          {/if}
        </section>
      {:else}
        <section class="intro">
          <h2>New game</h2>
          <NewGameForm
            bind:opts
            bind:opponent
            levels={info?.aiLevels ?? []}
            sizes={info?.boardSizes ?? [9, 13, 19]}
            {ready}
            evenKomi={EVEN_KOMI}
            handicapKomi={HANDICAP_KOMI}
            onstart={newGame}
          />
        </section>
      {/if}

      <footer class="tools">
        {#if game}
          <button class="newgame" onclick={() => (newGameOpen = true)}>
            <Icon name="plus" size={15} /> New game
          </button>
        {/if}
        <div class="row">
          <button
            class="ghost"
            onclick={reviewThisGame}
            disabled={!game || !ready}
            title="Analyse this game"
          >
            <Icon name="review" size={15} /> Review
          </button>
          <button
            class="ghost"
            onclick={openSgf}
            disabled={!ready}
            title="Open an SGF file"
          >
            <Icon name="folder" size={15} /> Open
          </button>
          <span class="spacer"></span>
          <button
            class="icon"
            onclick={() => (soundOpen = true)}
            disabled={!feedback}
            title="Sound"
            aria-label="Sound"
          >
            <Icon name="volume" size={17} />
          </button>
          <button
            class="icon"
            onclick={() => (settingsOpen = true)}
            disabled={!feedback}
            title="Feedback settings"
            aria-label="Feedback settings"
          >
            <Icon name="sliders" size={17} />
          </button>
          <button
            class="icon"
            onclick={openSetup}
            title="Engine"
            aria-label="Engine"
          >
            <Icon name="chip" size={17} />
          </button>
        </div>
        <label class="preset">
          <span class="eyebrow">Feedback</span>
          <select bind:value={preset} onchange={changePreset}>
            {#each PRESETS as p (p.id)}
              <option value={p.id}>{p.label}</option>
            {/each}
            {#if preset === "custom"}<option value="custom">Custom</option>{/if}
          </select>
          {#if info}<span class="faint version">v{info.version}</span>{/if}
        </label>
        <div class="preset">
          <span class="eyebrow">Sound</span>
          <button
            class="ghost soundset"
            disabled={!feedback}
            onclick={() => (soundOpen = true)}
            title="Sound set, heartbeat, stone and volume"
          >
            <Icon name="volume" size={15} />
            {SOUND_SETS.find((s) => s.id === feedback?.sound_set)?.label ??
              "Sound"}
            {#if feedback?.mute}<span class="faint">· muted</span>{/if}
          </button>
        </div>
      </footer>
    </aside>
  {/if}

  {#if error}
    <div class="toast" role="alert">{error}</div>
  {/if}

  {#if newGameOpen}
    <div
      class="backdrop"
      role="presentation"
      onclick={(e) => e.target === e.currentTarget && (newGameOpen = false)}
    >
      <div class="dialog newgame-dialog" role="dialog" aria-label="New game">
        <header>
          <h2>New game</h2>
          <button
            class="icon"
            onclick={() => (newGameOpen = false)}
            aria-label="Close"><Icon name="close" /></button
          >
        </header>
        <NewGameForm
          bind:opts
          bind:opponent
          levels={info?.aiLevels ?? []}
          sizes={info?.boardSizes ?? [9, 13, 19]}
          {ready}
          evenKomi={EVEN_KOMI}
          handicapKomi={HANDICAP_KOMI}
          onstart={newGame}
        />
      </div>
    </div>
  {/if}
  {#if setup && (setupRequired || setupOpen)}
    <Setup
      info={setup}
      {engine}
      ondone={setupDone}
      onclose={setupRequired ? null : () => (setupOpen = false)}
    />
  {/if}
  {#if soundOpen && feedback}
    <SoundMenu
      config={feedback}
      soundSets={info?.soundSets ?? []}
      aliases={info?.soundAliases ?? {}}
      onsaved={(c) => {
        feedback = c;
        preset = c.preset;
      }}
      onerror={showError}
      onclose={() => (soundOpen = false)}
      onmore={() => {
        soundOpen = false;
        settingsOpen = true;
      }}
    />
  {/if}
  {#if settingsOpen && feedback}
    <Settings
      config={feedback}
      onsaved={settingsSaved}
      onclose={() => (settingsOpen = false)}
      onpickfile={pickSoundFile}
      sounds={info?.sounds ?? []}
      roles={info?.setRoles ?? []}
      soundSets={info?.soundSets ?? []}
      aliases={info?.soundAliases ?? {}}
    />
  {/if}
</main>

<style>
  main {
    height: 100vh;
    display: grid;
    grid-template-columns: 1fr 360px;
    background: radial-gradient(
      120% 90% at 40% 45%,
      #1f1b16 0%,
      var(--ink-1) 55%,
      var(--ink-0) 100%
    );
  }

  /* ---------------------------------------------------------- stage */
  .stage {
    position: relative;
    display: grid;
    place-items: center;
    padding: 2.5rem;
    min-width: 0;
  }
  .welcome {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    text-align: center;
    pointer-events: none;
    animation: fade-in 0.8s var(--ease);
  }
  .welcome .mark {
    color: var(--gold);
    opacity: 0.9;
    margin-bottom: 0.6rem;
  }
  .welcome h1 {
    font-size: 4.2rem;
    font-weight: 500;
    line-height: 1;
    letter-spacing: 0.08em;
  }
  .welcome p {
    font-family: var(--serif);
    font-style: italic;
    font-size: 1.35rem;
    color: var(--paper-2);
    margin: 0.4rem 0 0;
  }

  /* ---------------------------------------------------------- panel */
  .panel {
    display: flex;
    flex-direction: column;
    gap: 1.25rem;
    padding: 1.4rem 1.5rem 1.1rem;
    background: linear-gradient(
      180deg,
      rgba(35, 31, 26, 0.55),
      rgba(26, 23, 19, 0.75)
    );
    border-left: 1px solid var(--line);
    box-shadow: -30px 0 60px -30px rgba(0, 0, 0, 0.6);
    overflow: hidden;
    min-height: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .brand .logo {
    color: var(--gold);
  }
  .brand .word {
    font-family: var(--serif);
    font-size: 1.45rem;
    font-weight: 600;
    letter-spacing: 0.06em;
  }
  .engine {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 11.5px;
    color: var(--paper-3);
  }
  .engine i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--gold);
    box-shadow: 0 0 8px var(--gold);
    animation: breathe 1.6s ease-in-out infinite;
  }
  .engine.ready i {
    background: #86c79a;
    box-shadow: 0 0 6px rgba(134, 199, 154, 0.6);
    animation: none;
  }
  .engine.error i {
    background: var(--shu);
    box-shadow: 0 0 6px var(--shu);
    animation: none;
  }
  @keyframes breathe {
    50% {
      opacity: 0.3;
    }
  }

  .notice {
    font-size: 12.5px;
    margin: 0;
    padding: 0.6rem 0.75rem;
    border-radius: var(--radius-sm);
    background: var(--ink-3);
    border: 1px solid var(--line);
    color: var(--paper-2);
    white-space: pre-wrap;
  }
  .notice.bad {
    border-color: rgba(208, 80, 63, 0.35);
    color: #e9b3a9;
  }

  /* players */
  .players {
    display: grid;
    gap: 0.15rem;
  }
  .player {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 0.7rem;
    padding: 0.45rem 0.6rem;
    border-radius: var(--radius-sm);
    color: var(--paper-2);
    transition: background 0.3s var(--ease);
  }
  .player.active {
    background: rgba(236, 224, 200, 0.045);
    color: var(--paper);
    box-shadow: inset 2px 0 0 var(--gold);
  }
  .player .who {
    font-weight: 500;
  }
  .player .tag {
    font-weight: 400;
    margin-left: 0.3rem;
  }
  .caps {
    font-size: 11.5px;
  }
  .stone {
    width: 14px;
    height: 14px;
    border-radius: 50%;
  }
  .stone.black {
    background: radial-gradient(circle at 35% 30%, #666, #0a0a0a 70%);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.1);
  }
  .stone.white {
    background: radial-gradient(circle at 35% 30%, #fff, #cfc7b6 80%);
  }

  /* balance bar: Black's share on the left */
  .balance {
    display: grid;
    gap: 0.45rem;
  }
  .bar {
    position: relative;
    height: 6px;
    border-radius: 6px;
    background: linear-gradient(180deg, #f4efe4, #d9d1c1);
    box-shadow: 0 0 0 1px var(--line-2);
    overflow: hidden;
  }
  .bar .b {
    position: absolute;
    inset: 0 auto 0 0;
    background: linear-gradient(180deg, #3a3936, #0a0a0a);
    box-shadow: 1px 0 0 rgba(0, 0, 0, 0.5);
    transition: width 0.8s var(--ease);
  }
  .bar .tick {
    position: absolute;
    left: 50%;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--gold);
  }
  .legend {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    color: var(--paper-2);
  }
  .legend b {
    color: var(--paper);
    font-weight: 600;
  }

  .status {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    font-family: var(--serif);
    font-size: 1.3rem;
    line-height: 1.2;
  }
  .status .move {
    margin-left: auto;
    font-family: var(--sans);
    font-size: 11.5px;
  }
  .status.over {
    color: var(--gold-2);
  }
  .pulse {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--gold);
    align-self: center;
    animation: breathe 1.1s ease-in-out infinite;
  }

  /* verdict card */
  .card {
    position: relative;
    padding: 0.85rem 1rem 0.9rem;
    border-radius: var(--radius);
    background: linear-gradient(180deg, var(--ink-3), var(--ink-2));
    border: 1px solid var(--line);
    overflow: hidden;
    animation: rise 0.35s var(--ease);
  }
  .card::before {
    content: "";
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--accent, transparent);
  }
  .card::after {
    content: "";
    position: absolute;
    inset: 0;
    background: radial-gradient(
      90% 120% at 0% 0%,
      color-mix(in srgb, var(--accent, transparent) 14%, transparent),
      transparent 60%
    );
    pointer-events: none;
  }
  .card.empty p {
    margin: 0.3rem 0 0;
  }
  .grade {
    font-family: var(--serif);
    font-size: 2.15rem;
    font-weight: 500;
    line-height: 1.15;
    margin-top: 0.1rem;
  }
  .refining {
    font-family: var(--sans);
    font-size: 11px;
    color: var(--paper-3);
    letter-spacing: 0.05em;
    vertical-align: middle;
    animation: breathe 1.4s ease-in-out infinite;
  }
  .detail {
    display: flex;
    gap: 0.9rem;
    color: var(--paper-2);
  }
  .note {
    margin: 0.45rem 0 0;
    font-size: 12.5px;
    color: var(--paper-2);
  }
  .note.warn {
    color: var(--gold-2);
  }

  .actions {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.5rem;
  }
  .actions button {
    display: inline-flex;
    justify-content: center;
    align-items: center;
    gap: 0.4rem;
    color: var(--paper-2);
  }
  .actions button:hover:not(:disabled) {
    color: var(--paper);
  }

  /* moves */
  .moves {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .moves ol {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    flex: 1;
    min-height: 0;
    mask-image: linear-gradient(180deg, #000 85%, transparent);
  }
  .moves li {
    display: grid;
    grid-template-columns: 2rem 2.8rem 1fr auto;
    gap: 0.4rem;
    padding: 0.28rem 0.1rem;
    border-bottom: 1px solid var(--line);
    font-size: 12.5px;
    animation: fade-in 0.3s var(--ease);
  }
  .moves .g {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    color: var(--paper-2);
  }
  .moves .g i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }
  .small {
    font-size: 12.5px;
    margin: 0;
  }

  .intro {
    flex: 1;
    overflow-y: auto;
    display: grid;
    align-content: start;
    gap: 1.1rem;
  }
  .intro h2,
  .newgame-dialog h2 {
    font-size: 1.7rem;
  }

  /* footer tools */
  .tools {
    display: grid;
    gap: 0.6rem;
    padding-top: 0.9rem;
    border-top: 1px solid var(--line);
  }
  .tools .row {
    display: flex;
    align-items: center;
    gap: 0.15rem;
  }
  .tools .row button.ghost {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.4rem 0.6rem;
  }
  .spacer {
    flex: 1;
  }
  .newgame {
    display: inline-flex;
    justify-content: center;
    align-items: center;
    gap: 0.4rem;
    border-color: rgba(201, 164, 92, 0.45);
    color: var(--gold-2);
  }
  .newgame:hover:not(:disabled) {
    border-color: var(--gold);
    background: var(--gold-soft);
  }
  .preset {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .preset select {
    padding-top: 0.25rem;
    padding-bottom: 0.25rem;
    font-size: 12.5px;
  }
  .soundset {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.3rem 0.6rem;
    font-size: 12.5px;
  }
  .version {
    margin-left: auto;
    font-size: 11px;
  }

  .newgame-dialog {
    width: min(420px, 94vw);
    padding: 1.4rem 1.5rem 1.5rem;
  }
  .newgame-dialog header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 1.1rem;
  }

  .toast {
    position: fixed;
    left: 1.5rem;
    bottom: 1.5rem;
    max-width: min(520px, 60vw);
    padding: 0.75rem 1rem;
    border-radius: var(--radius);
    background: rgba(35, 31, 26, 0.95);
    border: 1px solid rgba(208, 80, 63, 0.4);
    box-shadow: var(--shadow-lg);
    color: #ecc4bb;
    font-size: 12.5px;
    white-space: pre-wrap;
    z-index: 30;
    animation: rise 0.3s var(--ease);
  }
</style>
