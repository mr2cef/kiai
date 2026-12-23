<script lang="ts">
  // Kiai's two places, Play and Review, with the same bar on top. What goes
  // where: docs/UI_STRUCTURE.md.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import {
    api,
    onEngineInfo,
    onGameEvent,
    pickSgfToOpen,
    pickSgfToSave,
    pickSoundFile,
  } from "$lib/api";
  import InfoDialog from "$lib/review/InfoDialog.svelte";
  import NumberDialog from "$lib/review/NumberDialog.svelte";
  import OpenDialog from "$lib/review/OpenDialog.svelte";
  import Review from "$lib/review/Review.svelte";
  import TogetherDialog from "$lib/review/TogetherDialog.svelte";
  import { atMove } from "$lib/review/nav";
  import Settings, { type Tab } from "$lib/settings/Settings.svelte";
  import Setup from "$lib/setup/Setup.svelte";
  import Board from "$lib/board/Board.svelte";
  import GamePanel from "$lib/play/GamePanel.svelte";
  import NewGameDialog from "$lib/play/NewGameDialog.svelte";
  import { defaultOpponent, inWords, needsHumanNet } from "$lib/play/opponent";
  import Dialog from "$lib/ui/Dialog.svelte";
  import TopBar, { type Place } from "$lib/ui/TopBar.svelte";
  import { isHelpKey, isTyping } from "$lib/ui/shortcuts";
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
    ReviewSource,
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
  /** What to open once the user gives up the changes to this record. */
  let confirmOpen = $state<(() => void) | null>(null);
  /** The window is being closed with unsaved changes. */
  let confirmClose = $state(false);
  const appWindow = getCurrentWindow();
  let reviewDialog = $state<"open" | "together" | "info" | "number" | null>(
    null,
  );
  /** A dialog has the keyboard: screen shortcuts stay quiet. */
  let dialogOpen = $derived(
    settingsOpen ||
      newGameOpen ||
      !!confirmOpen ||
      confirmClose ||
      !!reviewDialog ||
      setupRequired,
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
    const unlisten = [
      onGameEvent(handle),
      onEngineInfo(engineChanged),
      appWindow.onCloseRequested((e) => {
        if (!review || !Object.values(review.unsaved).some(Boolean)) return;
        e.preventDefault();
        confirmClose = true;
      }),
    ];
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
  function showSource(s: ReviewSource) {
    if (s === "game") return reviewGame();
    return showReview(s === "file" ? api.reviewShowFile : api.reviewShowShared);
  }

  /** The Review tab: what was shown last, or that there is nothing yet. */
  function toReview() {
    if (review && review.source !== "game") return showSource(review.source);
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

  /** Opens a record, unless the user wants to keep changes to this one. */
  function replaceFile(open: () => void) {
    reviewDialog = null;
    if (review?.unsaved.file) confirmOpen = open;
    else open();
  }
  const openSgf = () =>
    replaceFile(async () => {
      const path = await pickSgfToOpen();
      if (path) await openRecord(() => api.reviewOpen(path, prefs.visits));
    });
  const openText = (text: string) =>
    replaceFile(() => openRecord(() => api.reviewOpenText(text, prefs.visits)));
  const openEmpty = (size: number) =>
    replaceFile(() =>
      showReview(() => api.reviewNew(size, EVEN_KOMI, prefs.visits)),
    );

  const openRecord = (
    open: () => Promise<{ review: ReviewState; games: number }>,
  ) => showReview(async () => (await open()).review);

  async function goToMove(n: number) {
    reviewDialog = null;
    if (!review) return;
    const id = atMove(review.nodes, review.line, n);
    if (id === null) return showError(`This line has no move ${n}.`);
    await showReview(() => api.reviewGoto(id));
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
      onsave={saveSgf}
      ondialog={(d) => (reviewDialog = d)}
      file={baseName}
      hasGame={!!game}
      {running}
      onsource={showSource}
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
            game record, or join a friend's review.
          </p>
          <button class="primary" onclick={() => (reviewDialog = "open")}
            >Open…</button
          >
          <button onclick={() => (reviewDialog = "together")}>Together…</button>
        </div>
      {:else if game}
        <GamePanel
          {game}
          rated={lastRated}
          canPass={!!ghost}
          bind:confirmResign
          onpass={pass}
          onundo={undo}
          onresign={resign}
          onhurry={hurry}
          onreview={reviewGame}
          onnewgame={openNewGame}
        />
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
  {#if reviewDialog === "open"}
    <OpenDialog
      sizes={info?.boardSizes ?? [9, 13, 19]}
      onfile={openSgf}
      ontext={openText}
      onempty={openEmpty}
      onclose={() => (reviewDialog = null)}
    />
  {:else if reviewDialog === "together"}
    <TogetherDialog
      {review}
      onupdate={(r) => (review = r)}
      onjoined={(r) => {
        review = r;
        mode = "review";
        setHeartbeat(null);
        reviewDialog = null;
      }}
      onerror={showError}
      onclose={() => (reviewDialog = null)}
    />
  {:else if reviewDialog === "info" && review}
    <InfoDialog
      {review}
      onsave={(values) =>
        showReview(() => api.reviewChange({ type: "info", values }))}
      onclose={() => (reviewDialog = null)}
    />
  {:else if reviewDialog === "number" && review}
    <NumberDialog
      last={review.nodes[review.line[review.line.length - 1]].moveNumber}
      ongo={goToMove}
      onclose={() => (reviewDialog = null)}
    />
  {/if}
  {#if confirmOpen}
    <Dialog
      title="Open another file?"
      width={400}
      onclose={() => (confirmOpen = null)}
    >
      <p>
        Your changes to {baseName ?? "this game record"} are not saved and will be
        lost.
      </p>
      <div class="confirm">
        <button
          class="danger"
          onclick={() => {
            const open = confirmOpen;
            confirmOpen = null;
            open?.();
          }}>Open without saving</button
        >
        <button class="quiet" onclick={() => (confirmOpen = null)}
          >Cancel</button
        >
      </div>
    </Dialog>
  {/if}
  {#if confirmClose}
    <Dialog
      title="Close Kiai?"
      width={400}
      onclose={() => (confirmClose = false)}
    >
      <p>Your changes in Review are not saved and will be lost.</p>
      <div class="confirm">
        <button class="danger" onclick={() => appWindow.destroy()}
          >Close without saving</button
        >
        <button class="quiet" onclick={() => (confirmClose = false)}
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
    grid-template-columns: 1fr 360px;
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
    overflow: hidden auto;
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
  .confirm {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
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
