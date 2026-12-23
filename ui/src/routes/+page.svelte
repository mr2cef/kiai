<script lang="ts">
  // Kiai's two places, Play and Review, with the same bar on top. What goes
  // where: docs/UI_STRUCTURE.md.
  import { onMount } from "svelte";
  import {
    api,
    onEngineInfo,
    onGameEvent,
    pickSgfToOpen,
    pickSgfToSave,
    pickSoundFile,
  } from "$lib/api";
  import Review from "$lib/review/Review.svelte";
  import Settings, { type Tab } from "$lib/settings/Settings.svelte";
  import Setup from "$lib/setup/Setup.svelte";
  import Board from "$lib/board/Board.svelte";
  import NewGameDialog from "$lib/play/NewGameDialog.svelte";
  import { defaultOpponent, inWords, needsHumanNet } from "$lib/play/opponent";
  import Dialog from "$lib/ui/Dialog.svelte";
  import TopBar, { type Place } from "$lib/ui/TopBar.svelte";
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
    size: prefs.size,
    komi: 7.5,
    human: prefs.color,
    visits: 200,
    strength: { type: "full" },
    handicap: prefs.handicap,
    thinkingSecs: 0,
  });
  /** The captured stones are heard just after the stone lands. */
  const CAPTURE_DELAY_MS = 120;
  /** Komi for even games; handicap games use 0.5. */
  const EVEN_KOMI = 7.5;
  const HANDICAP_KOMI = 0.5;
  let mode = $state<Place>("play");
  let review = $state<ReviewState | null>(null);
  /** The opponent chosen in the form: the last one, else the default. */
  let picked = $state<AiStrength | null>(prefs.opponent);
  let humanNet = $derived(setup?.models.human ?? null);
  let opponent = $derived(picked ?? defaultOpponent(!!humanNet?.installed));
  let newGameOpen = $state(false);
  let confirmResign = $state(false);
  /** Opening another file would lose the variations in this one. */
  let confirmOpen = $state(false);
  /** A dialog has the keyboard: screen shortcuts stay quiet. */
  let dialogOpen = $derived(
    settingsOpen || newGameOpen || confirmOpen || setupRequired,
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

  let running = $derived(!!game && !game.result && game.moveNumber > 0);
  /** What a new game would end or lose. */
  let newGameWarning = $derived(
    [
      running && "This ends the game you are playing.",
      review?.unsaved.game &&
        "The variations you tried in its review are not saved.",
    ]
      .filter(Boolean)
      .join(" ") || null,
  );
  let baseName = $derived(review?.openFile?.split(/[\\/]/).pop() ?? null);

  function openSettings(tab: Tab = settingsTab) {
    settingsTab = tab;
    settingsOpen = true;
  }

  const openNewGame = () => (newGameOpen = true);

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
        newGameOpen = false;
        lastRated = null;
        mode = "play";
      }
      const changed =
        state.moveNumber !== before || !!state.result !== !!game?.result;
      game = state;
      if (!state.result) confirmResign = false;
      if (mode === "play") setHeartbeat(state.heartbeat);
      else if (changed && review?.source === "game") reviewGame();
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
    const unlisten = [onGameEvent(handle), onEngineInfo(engineChanged)];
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
        openSettings("help");
        return;
      }
      if (e.key === " " && mode === "play" && game?.canHurry && !onControl(e)) {
        e.preventDefault();
        hurry();
        return;
      }
      if (!(e.ctrlKey || e.metaKey)) return;
      const k: Record<string, () => void> = {
        "1": toPlay,
        "2": toReview,
        n: openNewGame,
        o: openSgf,
        s: saveSgf,
        ",": () => openSettings(),
      };
      if (mode === "play") k.z = undo;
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
      prefs.size = opts.size;
      prefs.color = opts.human;
      prefs.handicap = opts.handicap;
      newGameOpen = false;
      mode = "play";
    } catch (e) {
      showError(e);
    }
  }

  function toPlay() {
    mode = "play";
    if (game) setHeartbeat(game.heartbeat);
  }

  /** Shows a review. The game and a file each keep their own. */
  async function showReview(get: () => Promise<ReviewState>) {
    try {
      review = await get();
      mode = "review";
      setHeartbeat(null);
    } catch (e) {
      showError(e);
    }
  }
  const reviewGame = () =>
    showReview(() => api.reviewCurrentGame(prefs.visits));
  const reviewFile = () => showReview(api.reviewShowFile);

  /** The Review tab: what was shown last, or that there is nothing yet. */
  function toReview() {
    if (review?.source === "file") return reviewFile();
    if (game) return reviewGame();
    mode = "review";
    setHeartbeat(null);
  }

  function engineChanged(i: EngineInfo) {
    const started = i.status === "ready" && engine?.status !== "ready";
    engine = i;
    // A review opened before KataGo was ready is analysed now.
    if (started && mode === "review" && review) toReview();
  }

  function openSgf() {
    if (review?.unsaved.file) confirmOpen = true;
    else chooseSgf();
  }

  async function chooseSgf() {
    confirmOpen = false;
    const path = await pickSgfToOpen();
    if (!path) return;
    await showReview(async () => {
      const { review: r, games } = await api.reviewOpen(path, prefs.visits);
      if (games > 1)
        showError(
          `The file holds ${games} games; showing the first. Saving keeps all of them.`,
        );
      return r;
    });
  }

  /** Saves what is on the board: the review shown, or the game so far. */
  async function saveSgf() {
    try {
      let r = review;
      if (mode === "play") {
        if (!game) return showError("Nothing to save yet.");
        r = await api.reviewCurrentGame(prefs.visits);
      }
      if (!r) return showError("Nothing to save yet.");
      const path = await pickSgfToSave(
        r.file ?? `kiai-${r.info.date ?? "game"}.sgf`,
      );
      review = path ? await api.reviewSave(path) : r;
    } catch (e) {
      showError(e);
    }
  }

  /** Space presses a focused button; it must not do two things. */
  const onControl = (e: KeyboardEvent) =>
    !!(e.target as HTMLElement | null)?.closest?.("button, summary, a");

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

{#snippet bar()}
  <TopBar
    place={mode}
    {muted}
    canMute={!!feedback}
    onplace={(p) => (p === "play" ? toPlay() : toReview())}
    onmute={toggleMute}
    onsettings={() => openSettings()}
  />
  {#if !ready && engine?.status !== "error"}
    <p class="faint small">{engineText(engine)}</p>
  {/if}
  {#if engine?.status === "error"}
    <p class="notice">
      {engine.message ?? engineText(engine)}
      <button class="quiet" onclick={() => openSettings("engine")}
        >Engine settings</button
      >
    </p>
  {/if}
{/snippet}

<main>
  {#if mode === "review" && review}
    <Review
      {review}
      onupdate={(r) => (review = r)}
      onerror={showError}
      paused={dialogOpen}
      {bar}
      onopen={openSgf}
      onsave={saveSgf}
      file={baseName}
      hasGame={!!game}
      {running}
      ongame={reviewGame}
      onfile={reviewFile}
    />
  {:else}
    <section class="stage">
      {#if game && mode === "play"}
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
      {@render bar()}
      {#if info?.feedbackErrors.length}
        <p class="notice">
          feedback.toml has errors, using the defaults: {info.feedbackErrors.join(
            "; ",
          )}
        </p>
      {/if}

      {#if mode === "review"}
        <div class="empty">
          <h2>Nothing to review yet</h2>
          <p class="muted">
            Your game appears here as soon as you start one. You can also open a
            game record.
          </p>
          <button class="primary" onclick={openSgf}>Open SGF…</button>
        </div>
      {:else if game}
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
              <button class="primary" onclick={reviewGame}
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
                <button
                  onclick={pass}
                  disabled={!ghost}
                  title={ghost ? undefined : "Wait for your turn"}>Pass</button
                >
                {#if !online}
                  <button
                    onclick={undo}
                    disabled={game.moveNumber === 0}
                    title={game.moveNumber === 0
                      ? "No move to take back yet"
                      : undefined}>Undo</button
                  >
                {/if}
                <button onclick={() => (confirmResign = true)}>Resign</button>
              </div>
            {/if}
          {/if}
          <button class:primary={!game.result} onclick={openNewGame}
            >New game…</button
          >
        </div>
      {:else}
        <div class="empty">
          <h2>No game yet</h2>
          {#if prefs.opponent}
            <p class="muted">
              Last time: {inWords(prefs.opponent)} · {prefs.size}×{prefs.size} · you
              played {prefs.color === "black" ? "Black" : "White"}
            </p>
          {/if}
          <button class="primary" onclick={openNewGame}>New game…</button>
          <p class="faint small">To look at a game record, go to Review.</p>
        </div>
      {/if}
    </aside>
  {/if}

  {#if error}
    <div class="toast" role="alert">{error}</div>
  {/if}

  {#if newGameOpen}
    <NewGameDialog
      bind:opts
      bind:opponent={() => opponent, (o) => (picked = o)}
      {humanNet}
      onmodels={setupDone}
      levels={info?.aiLevels ?? []}
      responseSteps={feedback?.thinking.steps ?? []}
      sizes={info?.boardSizes ?? [9, 13, 19]}
      {ready}
      visits={prefs.visits}
      evenKomi={EVEN_KOMI}
      handicapKomi={HANDICAP_KOMI}
      warning={newGameWarning}
      onstart={newGame}
      onerror={showError}
      onclose={() => (newGameOpen = false)}
    />
  {/if}
  {#if confirmOpen}
    <Dialog
      title="Open another file?"
      width={400}
      onclose={() => (confirmOpen = false)}
    >
      <p>
        Your changes to {baseName ?? "this game record"} are not saved and will be
        lost.
      </p>
      <div class="confirm">
        <button class="danger" onclick={chooseSgf}>Open without saving</button>
        <button class="quiet" onclick={() => (confirmOpen = false)}
          >Cancel</button
        >
      </div>
    </Dialog>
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

  .empty {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .empty .primary {
    height: 44px;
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
