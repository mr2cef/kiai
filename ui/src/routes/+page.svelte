<script lang="ts">
  // The play screen: the board, and a side panel with only what a game
  // needs. Everything else is in the menu (☰) or in Settings.
  import { onMount } from "svelte";
  import {
    api,
    onEngineInfo,
    onGameEvent,
    pickSgfToOpen,
    pickSoundFile,
  } from "$lib/api";
  import Review from "$lib/review/Review.svelte";
  import Settings, { type Tab } from "$lib/settings/Settings.svelte";
  import Setup from "$lib/setup/Setup.svelte";
  import Board from "$lib/board/Board.svelte";
  import NewGameForm from "$lib/play/NewGame.svelte";
  import Online from "$lib/play/Online.svelte";
  import { defaultOpponent, needsHumanNet } from "$lib/play/opponent";
  import Icon from "$lib/ui/Icon.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import Shortcuts from "$lib/ui/Shortcuts.svelte";
  import { isHelpKey, isTyping } from "$lib/ui/shortcuts";
  import { GRADE_LABEL, formatLead, formatPercent } from "$lib/feedback/grades";
  import { gradeColor, prefs } from "$lib/theme/prefs.svelte";
  import {
    configureCustomSounds,
    onAudioError,
    playCue,
    preload,
    setHeartbeat,
    STONE_SOUNDS,
  } from "$lib/feedback/sounds";
  import type {
    AiStrength,
    AppInfo,
    Color,
    EngineInfo,
    FeedbackConfig,
    GameEvent,
    GameState,
    NewGame,
    Point,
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
  let feedback = $state<FeedbackConfig | null>(null);
  let settingsOpen = $state(false);
  let settingsTab = $state<Tab>("feedback");
  let setup = $state<SetupInfo | null>(null);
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
    thinkingSecs: 0,
  });
  /** The captured stones are heard just after the stone lands. */
  const CAPTURE_DELAY_MS = 120;
  /** Komi for even games; handicap games use 0.5. */
  const EVEN_KOMI = 7.5;
  const HANDICAP_KOMI = 0.5;
  let mode = $state<"play" | "review">("play");
  let review = $state<ReviewState | null>(null);
  /** The opponent chosen in the form: the last one, else the default. */
  let picked = $state<AiStrength | null>(prefs.opponent);
  let humanNet = $derived(setup?.models.human ?? null);
  let opponent = $derived(picked ?? defaultOpponent(!!humanNet?.installed));
  let newGameOpen = $state(false);
  let onlineOpen = $state(false);
  let confirmResign = $state(false);
  let shortcutsOpen = $state(false);
  /** A dialog has the keyboard: screen shortcuts stay quiet. */
  let dialogOpen = $derived(
    settingsOpen || onlineOpen || newGameOpen || shortcutsOpen || setupRequired,
  );

  let ready = $derived(engine?.status === "ready");
  /** Against a friend over the internet. */
  let online = $derived(game?.online ?? null);
  /** KataGo is needed to play (online without feedback it is not). */
  let canPlay = $derived(ready || (!!online && !online.feedback));
  let ghost = $derived<Color | null>(
    game &&
      canPlay &&
      (!online || online.connected) &&
      !game.thinking &&
      !game.result &&
      game.toMove === game.human
      ? game.human
      : null,
  );
  let muted = $derived(!!feedback?.mute);

  let menu = $derived<MenuItem[]>([
    { label: "New game", keys: "Ctrl N", disabled: !game, run: startNewGame },
    { label: "Play a friend online…", run: () => (onlineOpen = true) },
    {
      label: "Review this game",
      disabled: !game || !ready,
      run: reviewThisGame,
    },
    { label: "Open SGF file…", keys: "Ctrl O", disabled: !ready, run: openSgf },
    "separator",
    { label: "Settings", keys: "Ctrl ,", run: () => openSettings() },
    {
      label: "Keyboard shortcuts",
      keys: "?",
      run: () => (shortcutsOpen = true),
    },
  ]);

  function openSettings(tab: Tab = settingsTab) {
    settingsTab = tab;
    settingsOpen = true;
  }

  function startNewGame() {
    if (game) newGameOpen = true;
  }

  async function setupDone() {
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
      if (state.online && !game?.online) {
        // An online game just started (the friend accepted).
        onlineOpen = false;
        newGameOpen = false;
        lastRated = null;
      }
      game = state;
      if (!state.result) confirmResign = false;
      setHeartbeat(state.heartbeat);
      if (state.stoneSound?.sound) preload(state.stoneSound.sound);
      if (
        state.stoneSound &&
        state.moveNumber > before &&
        state.lastMove &&
        !state.lastWasPass
      ) {
        playCue(state.stoneSound, 1);
        const capture = state.captureSound;
        if (capture) setTimeout(() => playCue(capture, 1), CAPTURE_DELAY_MS);
      }
    } else if (e.type === "moveRated") {
      const { type: _, ...rated } = e;
      lastRated = rated;
      if (rated.cue) {
        playCue(rated.cue);
        if (rated.cue.visual === "flash") {
          flash = {
            color: gradeColor(rated.rating.grade, rated.cue.color),
            key: (flash?.key ?? 0) + 1,
          };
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
    api.feedbackConfig().then((c) => (feedback = c), showError);
    configureCustomSounds(api.readSound, showError);
    STONE_SOUNDS.forEach(preload);

    const keys = (e: KeyboardEvent) => {
      if (dialogOpen || isTyping(e)) return;
      if (isHelpKey(e)) {
        e.preventDefault();
        shortcutsOpen = true;
        return;
      }
      if (!(e.ctrlKey || e.metaKey)) return;
      // Ctrl , works in review too; the rest belongs to the play screen.
      const k: Record<string, () => void> =
        mode === "play"
          ? { z: undo, n: startNewGame, o: openSgf, ",": () => openSettings() }
          : { ",": () => openSettings() };
      const run = k[e.key.toLowerCase()];
      if (run) {
        e.preventDefault();
        run();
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
    confirmResign = false;
    try {
      opts.strength = $state.snapshot(opponent);
      opts.komi = opts.handicap >= 2 ? HANDICAP_KOMI : EVEN_KOMI;
      opts.visits = prefs.visits;
      opts.thinkingSecs = needsHumanNet(opponent)
        ? prefs.thinkingSecsHuman
        : prefs.thinkingSecs;
      game = await api.newGame($state.snapshot(opts));
      prefs.opponent = opts.strength;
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
      enterReview(await api.reviewCurrentGame(prefs.visits));
    } catch (e) {
      showError(e);
    }
  }

  async function openSgf() {
    if (!ready) return;
    const path = await pickSgfToOpen();
    if (!path) return;
    try {
      const { review: r, games } = await api.reviewOpen(path, prefs.visits);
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
    if (!game || game.moveNumber === 0 || game.online) return;
    lastRated = null;
    await api.undo().catch(showError);
  }
  const hurry = () => api.hurry().catch(showError);
  async function resign() {
    confirmResign = false;
    await api.resign().catch(showError);
  }

  async function toggleMute() {
    if (!feedback) return;
    try {
      feedback = await api.saveFeedbackConfig({
        ...$state.snapshot(feedback),
        mute: !feedback.mute,
      });
    } catch (e) {
      showError(e);
    }
  }

  const name = (g: GameState, c: Color) =>
    c === g.human ? "You" : g.online ? "Friend" : g.opponent;

  function resultText(g: GameState): string {
    const r = g.result!;
    if (r.type === "resign") return `${name(g, r.winner)} won by resignation`;
    if (!r.winner) return "Draw";
    return `${name(g, r.winner)} won by ${r.margin} points`;
  }

  function engineText(e: EngineInfo | null): string {
    switch (e?.status) {
      case "error":
        return "KataGo stopped";
      case "setup":
        return "KataGo needs setup";
      default:
        return "Starting KataGo…";
    }
  }
</script>

<main>
  {#if mode === "review" && review}
    <Review
      {review}
      onupdate={(r) => (review = r)}
      onerror={showError}
      onclose={leaveReview}
      paused={dialogOpen}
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
      {/if}
    </section>

    <aside class="side">
      <header class="bar">
        <Menu items={menu} />
        {#if !ready}
          <span
            class="engine"
            class:bad={engine?.status === "error"}
            title={engine?.message ?? ""}>{engineText(engine)}</span
          >
        {/if}
        <button
          class="icon"
          onclick={toggleMute}
          disabled={!feedback}
          aria-pressed={muted}
          aria-label={muted ? "Sound off" : "Sound on"}
          title={muted ? "Sound off" : "Sound on"}
          ><Icon name={muted ? "mute" : "volume"} size={18} /></button
        >
      </header>

      {#if engine?.status === "error" && engine.message}
        <p class="notice">
          {engine.message}
          <button class="quiet" onclick={() => openSettings("engine")}
            >Engine settings</button
          >
        </p>
      {/if}
      {#if info?.feedbackErrors.length}
        <p class="notice">
          feedback.toml has errors, using the defaults: {info.feedbackErrors.join(
            "; ",
          )}
        </p>
      {/if}

      {#if game}
        <div class="players">
          {#each ["black", "white"] as const as c (c)}
            {@const turn = !game.result && game.toMove === c}
            <div class="player" class:turn>
              <span class="stone {c}"></span>
              <span class="who" title={name(game, c)}>{name(game, c)}</span>
              {#if c !== game.human && online}
                <span class="faint"
                  >{online.connected ? "online" : "offline"}</span
                >
              {/if}
              <span class="state faint small">
                {#if turn && c !== game.human && game.thinking}
                  <span class="dot"></span> thinking
                  {#if game.canHurry}
                    <button class="quiet now" onclick={hurry}>Play now</button>
                  {/if}
                {:else if turn}
                  to play
                {/if}
              </span>
            </div>
          {/each}
        </div>

        {#if prefs.showWinrate && game.winrate != null}
          {@const black =
            game.human === "black" ? game.winrate : 1 - game.winrate}
          <div class="balance" title="KataGo's estimate">
            <div class="bar-track">
              <span style:width={formatPercent(black)}></span>
            </div>
            <span class="small muted num"
              >You {formatPercent(game.winrate)}{#if game.scoreLead != null}
                · {formatLead(game.scoreLead)}{/if}</span
            >
          </div>
        {/if}

        <div class="verdict" aria-live="polite">
          {#if game.counting}
            <p class="muted">
              {online && !online.host
                ? "Your friend's KataGo is counting…"
                : "KataGo is counting…"}
            </p>
          {:else if game.result}
            <p class="result">{resultText(game)}</p>
            <p class="faint small num">
              Captured: You {game.human === "black"
                ? game.capturesBlack
                : game.capturesWhite} · {name(
                game,
                game.human === "black" ? "white" : "black",
              )}
              {game.human === "black" ? game.capturesWhite : game.capturesBlack}
            </p>
            <div class="after">
              <button class="primary" onclick={reviewThisGame} disabled={!ready}
                >Review this game</button
              >
              {#if !online}
                <button class="quiet" onclick={undo}>Undo last move</button>
              {/if}
            </div>
          {:else if lastRated}
            {@const r = lastRated.rating}
            {@const color = gradeColor(r.grade, lastRated.cue?.color)}
            {#key lastRated.moveNumber}
              <div class="rating">
                <p class="grade" style:color>{GRADE_LABEL[r.grade]}</p>
                <p class="muted num">
                  {r.pointLoss < 0.05
                    ? "No points lost"
                    : `${r.pointLoss.toFixed(1)} points lost`}
                  {#if r.best && r.best.toUpperCase() !== r.move.toUpperCase()}
                    · KataGo: {r.best}
                  {/if}
                </p>
                {#if r.wasUrgent && r.grade === "brilliant"}
                  <p class="faint small">
                    Only one move was good here, and you found it.
                  </p>
                {/if}
                {#if lastRated.undone}
                  <p class="small">Taken back. Try again.</p>
                {/if}
              </div>
            {/key}
          {/if}
          {#if !game.result && game.lastWasPass && game.toMove === game.human}
            <p class="small passed">
              {online ? "Your friend" : game.opponent} passed. Pass too to end the
              game.
            </p>
          {/if}
          {#if online && !online.connected && !game.result}
            <p class="notice">
              The connection to your friend is lost. Start a new game or invite
              them again.
            </p>
          {/if}
        </div>

        <div class="foot">
          {#if !game.result}
            {#if confirmResign}
              <div class="confirm">
                <span>Resign this game?</span>
                <button class="danger" onclick={resign}>Resign</button>
                <button class="quiet" onclick={() => (confirmResign = false)}
                  >Cancel</button
                >
              </div>
            {:else}
              <div class="actions">
                <button onclick={pass} disabled={!ghost}>Pass</button>
                {#if !online}
                  <button onclick={undo} disabled={game.moveNumber === 0}
                    >Undo</button
                  >
                {/if}
                <button onclick={() => (confirmResign = true)}>Resign</button>
              </div>
            {/if}
          {/if}
          <button
            class:primary={!game.result}
            onclick={() => (newGameOpen = true)}>New game</button
          >
        </div>
      {:else}
        <div class="intro">
          <h2>New game</h2>
          <NewGameForm
            bind:opts
            bind:opponent={() => opponent, (o) => (picked = o)}
            {humanNet}
            onmodels={setupDone}
            levels={info?.aiLevels ?? []}
            thinkingSteps={feedback?.thinking.steps ?? []}
            sizes={info?.boardSizes ?? [9, 13, 19]}
            {ready}
            evenKomi={EVEN_KOMI}
            handicapKomi={HANDICAP_KOMI}
            onstart={newGame}
          />
        </div>
      {/if}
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
      <div class="dialog newgame" role="dialog" aria-label="New game">
        <header>
          <h2>New game</h2>
          <button
            class="icon"
            onclick={() => (newGameOpen = false)}
            aria-label="Close"><Icon name="close" size={18} /></button
          >
        </header>
        <div class="newgame-body">
          <NewGameForm
            bind:opts
            bind:opponent={() => opponent, (o) => (picked = o)}
            {humanNet}
            onmodels={setupDone}
            levels={info?.aiLevels ?? []}
            thinkingSteps={feedback?.thinking.steps ?? []}
            sizes={info?.boardSizes ?? [9, 13, 19]}
            {ready}
            evenKomi={EVEN_KOMI}
            handicapKomi={HANDICAP_KOMI}
            onstart={newGame}
          />
        </div>
      </div>
    </div>
  {/if}
  {#if onlineOpen}
    <Online
      sizes={info?.boardSizes ?? [9, 13, 19]}
      visits={prefs.visits}
      komi={EVEN_KOMI}
      onerror={showError}
      onclose={() => (onlineOpen = false)}
    />
  {/if}
  {#if shortcutsOpen}
    <Shortcuts onclose={() => (shortcutsOpen = false)} />
  {/if}
  {#if setup && setupRequired}
    <Setup info={setup} {engine} ondone={setupDone} />
  {/if}
  {#if settingsOpen && feedback && info}
    <Settings
      config={feedback}
      {info}
      {engine}
      bind:tab={settingsTab}
      onsaved={(c) => (feedback = c)}
      onerror={showError}
      onclose={() => (settingsOpen = false)}
      onpickfile={pickSoundFile}
      onengine={setupDone}
    />
  {/if}
</main>

<style>
  main {
    height: 100vh;
    display: grid;
    grid-template-columns: 1fr 340px;
    background: var(--bg);
  }

  .stage {
    position: relative;
    display: grid;
    place-items: center;
    padding: 32px;
    min-width: 0;
  }

  .side {
    display: flex;
    flex-direction: column;
    gap: 24px;
    min-height: 0;
    padding: 12px 20px 20px;
    background: var(--surface);
    border-left: 1px solid var(--line);
    overflow-y: auto;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin: 0 -8px;
  }
  .engine {
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .engine.bad {
    color: var(--danger);
  }
  .notice {
    font-size: var(--fs-sm);
    color: var(--text-2);
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--sunken);
    border: 1px solid var(--line-strong);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .notice button {
    margin-left: -14px;
  }

  .players {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .player {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 12px;
    border-radius: var(--radius);
  }
  .player.turn {
    background: var(--raised);
  }
  .who {
    font-weight: 600;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .player:not(.turn) .who {
    font-weight: 500;
    color: var(--text-2);
  }
  .state {
    margin-left: auto;
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .now {
    height: 28px;
    padding: 0 8px;
    margin-right: -8px;
    font-size: var(--fs-sm);
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    animation: breathe 1.4s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      opacity: 0.25;
    }
  }
  .stone {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    flex: none;
  }
  .stone.black {
    background: #121212;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.2);
  }
  .stone.white {
    background: #f2f0ea;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.25);
  }

  .balance {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .bar-track {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: #f2f0ea;
    overflow: hidden;
  }
  .bar-track span {
    display: block;
    height: 100%;
    background: #121212;
    transition: width 0.6s var(--ease);
  }

  .verdict {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 20px;
    border-top: 1px solid var(--line);
    min-height: 100px;
  }
  .rating {
    display: flex;
    flex-direction: column;
    gap: 4px;
    animation: rise 0.2s var(--ease);
  }
  .grade {
    font-size: var(--fs-xl);
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.15;
  }
  .result {
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .after {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 10px;
  }
  .passed {
    color: var(--accent);
  }

  .foot {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .actions {
    display: grid;
    grid-auto-columns: 1fr;
    grid-auto-flow: column;
    gap: 8px;
  }
  .confirm {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
  }
  .confirm span {
    flex: 1;
  }
  .foot > button {
    height: 44px;
  }

  .intro {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .newgame {
    width: min(420px, 100%);
  }
  .newgame-body {
    padding: 4px 24px 24px;
    overflow: auto;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 24px;
    transform: translateX(-50%);
    z-index: 60;
    max-width: min(560px, calc(100vw - 48px));
    padding: 10px 16px;
    border-radius: var(--radius);
    background: var(--raised);
    border: 1px solid var(--line-strong);
    box-shadow: 0 12px 32px -12px rgb(0 0 0 / 0.5);
    font-size: var(--fs-sm);
    animation: rise 0.2s var(--ease);
  }
</style>
