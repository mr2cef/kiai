<script lang="ts">
  // The sound menu: sound set, heartbeat, stone sound and volume. Every
  // change is saved at once. Per-grade cues stay in the feedback settings.
  import { api } from "../api";
  import { playCue } from "../feedback/sounds";
  import Icon from "../ui/Icon.svelte";
  import type { Cue, FeedbackConfig, SoundSet } from "../types";
  import {
    HEARTBEATS,
    SOUND_SETS,
    soundLabel,
    type SetSounds,
  } from "./soundList";

  type Props = {
    config: FeedbackConfig;
    soundSets: { id: SoundSet; sounds: SetSounds }[];
    aliases: Record<string, string>;
    onsaved: (c: FeedbackConfig) => void;
    onerror: (e: unknown) => void;
    onclose: () => void;
    /** Opens the full feedback settings. */
    onmore: () => void;
  };
  let { config, soundSets, aliases, onsaved, onerror, onclose, onmore }: Props =
    $props();

  let saving = $state(false);
  let master = $derived(config.master_volume);

  const setSounds = (id: SoundSet): SetSounds =>
    soundSets.find((s) => s.id === id)?.sounds ?? {};
  let active = $derived(setSounds(config.sound_set));

  /** Saves a change. The sound set is a taste and keeps the preset. */
  async function save(change: (c: FeedbackConfig) => void, custom = true) {
    const next = structuredClone($state.snapshot(config));
    change(next);
    if (custom) next.preset = "custom";
    saving = true;
    try {
      onsaved(await api.saveFeedbackConfig(next));
    } catch (e) {
      onerror(e);
    } finally {
      saving = false;
    }
  }

  // ------------------------------------------------------------ listening
  let timers: ReturnType<typeof setTimeout>[] = [];
  let playingId = $state<string | null>(null);

  function stop() {
    timers.forEach(clearTimeout);
    timers = [];
    playingId = null;
  }

  function cue(sound: string, volume = 1): Cue {
    return {
      sound,
      pitch: 0,
      volume: Math.min(1, volume * Math.max(master, 0.3)),
      repeat: 1,
      visual: "none",
      color: "#000000",
      badge: false,
    };
  }

  /** Plays `steps` ([seconds, file]) and marks `id` as playing meanwhile. */
  function sequence(id: string, steps: [number, string | null][]) {
    stop();
    playingId = id;
    let end = 0;
    for (const [t, s] of steps) {
      end = Math.max(end, t);
      if (s) timers.push(setTimeout(() => playCue(cue(s)), t * 1000));
    }
    timers.push(setTimeout(() => (playingId = null), (end + 1.5) * 1000));
  }

  /** A short game in the set: stones, a good move, a slip, a blunder. */
  function demoSet(id: SoundSet) {
    const s = setSounds(id);
    sequence(`set:${id}`, [
      [0, s.stone],
      [0.9, s.stone],
      [1.3, s.excellent],
      [3.2, s.stone],
      [4.1, s.stone],
      [4.5, s.inaccuracy],
      [6.4, s.stone],
      [7.3, s.stone],
      [7.7, s.blunder],
    ]);
  }

  /** Six beats at 60 bpm. */
  function demoHeart(id: string, file: string | null) {
    sequence(
      `hb:${id}`,
      [0, 1, 2, 3, 4, 5].map((i) => [i, file]),
    );
  }

  function demoStone(id: string, file: string | null) {
    sequence(`st:${id}`, [
      [0, file],
      [0.7, file],
      [1.6, file],
    ]);
  }

  const toggle = (id: string, start: () => void) =>
    playingId === id ? stop() : start();

  /** Heartbeat choices: the set's own, then the four recordings. */
  let heartChoices = $derived([
    {
      id: "heartbeat",
      label: "From the set",
      hint: soundLabel(active.heartbeat ?? "", aliases),
      file: active.heartbeat,
    },
    ...HEARTBEATS.map((h) => ({ ...h, file: h.id as string | null })),
  ]);

  /** Stone choices: the set's own, then each set's stone. */
  let stoneChoices = $derived([
    { id: "stone", label: "From the set", file: active.stone },
    ...SOUND_SETS.map((s) => ({
      id: setSounds(s.id).stone ?? "",
      label: s.label,
      file: setSounds(s.id).stone,
    })).filter((s) => s.id),
  ]);

  $effect(() => stop);
</script>

<div
  class="backdrop"
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && onclose()}
>
  <div class="dialog panel" role="dialog" aria-label="Sound">
    <header>
      <div>
        <span class="eyebrow">Settings</span>
        <h2>Sound</h2>
      </div>
      <button class="icon" onclick={onclose} aria-label="Close"
        ><Icon name="close" /></button
      >
    </header>

    <div class="body">
      <section>
        <h3>Sound set</h3>
        <div class="sets" role="radiogroup" aria-label="Sound set">
          {#each SOUND_SETS as set (set.id)}
            {@const on = config.sound_set === set.id}
            <div class="card" class:on>
              <button
                class="pick"
                role="radio"
                aria-checked={on}
                disabled={saving}
                onclick={() =>
                  !on && save((c) => (c.sound_set = set.id), false)}
              >
                <strong>{set.label}</strong>
                <span>{set.hint}</span>
              </button>
              <button
                class="listen"
                class:playing={playingId === `set:${set.id}`}
                onclick={() => toggle(`set:${set.id}`, () => demoSet(set.id))}
                title="Listen to a short game"
                aria-label={`Listen to ${set.label}`}
                ><Icon
                  name={playingId === `set:${set.id}` ? "close" : "play"}
                  size={13}
                /></button
              >
            </div>
          {/each}
        </div>
        <p class="faint note">
          Feedback sounds that name a role (stone, mistake …) play in the chosen
          set. Silence plays nothing for good moves, slips and mistakes.
        </p>
      </section>

      <section>
        <h3>
          Heartbeat
          <span class="sub faint">follows your winning chances</span>
        </h3>
        <label class="switch">
          <input
            type="checkbox"
            checked={config.heartbeat.enabled}
            disabled={saving}
            onchange={(e) => {
              const on = e.currentTarget.checked;
              save((c) => (c.heartbeat.enabled = on));
            }}
          />
          <span>Play a heartbeat during the game</span>
        </label>
        <div class="choices" class:off={!config.heartbeat.enabled}>
          {#each heartChoices as h (h.id)}
            {@const on = config.heartbeat.sound === h.id}
            <div class="choice" class:on>
              <button
                class="pick"
                role="radio"
                aria-checked={on}
                disabled={saving}
                title={h.hint}
                onclick={() =>
                  save((c) => {
                    c.heartbeat.sound = h.id;
                    c.heartbeat.enabled = true;
                  })}>{h.label}</button
              >
              <button
                class="listen"
                class:playing={playingId === `hb:${h.id}`}
                disabled={!h.file}
                onclick={() =>
                  toggle(`hb:${h.id}`, () => demoHeart(h.id, h.file))}
                aria-label={`Listen to heartbeat ${h.label}`}
                ><Icon
                  name={playingId === `hb:${h.id}` ? "close" : "play"}
                  size={12}
                /></button
              >
            </div>
          {/each}
        </div>
      </section>

      <section>
        <h3>Stone</h3>
        <label class="switch">
          <input
            type="checkbox"
            checked={config.stone.enabled}
            disabled={saving}
            onchange={(e) => {
              const on = e.currentTarget.checked;
              save((c) => (c.stone.enabled = on));
            }}
          />
          <span>Sound when a stone is placed</span>
        </label>
        <div class="choices" class:off={!config.stone.enabled}>
          {#each stoneChoices as s (s.id)}
            {@const on = config.stone.sound === s.id}
            <div class="choice" class:on>
              <button
                class="pick"
                role="radio"
                aria-checked={on}
                disabled={saving}
                onclick={() =>
                  save((c) => {
                    c.stone.sound = s.id;
                    c.stone.enabled = true;
                  })}>{s.label}</button
              >
              <button
                class="listen"
                class:playing={playingId === `st:${s.id}`}
                disabled={!s.file}
                onclick={() =>
                  toggle(`st:${s.id}`, () => demoStone(s.id, s.file))}
                aria-label={`Listen to stone ${s.label}`}
                ><Icon
                  name={playingId === `st:${s.id}` ? "close" : "play"}
                  size={12}
                /></button
              >
            </div>
          {/each}
        </div>
      </section>

      <section>
        <h3>Volume</h3>
        <div class="volume">
          <input
            type="range"
            min="0"
            max="1"
            step="0.05"
            value={config.master_volume}
            disabled={saving}
            aria-label="Master volume"
            onchange={(e) => {
              const v = Number(e.currentTarget.value);
              save((c) => (c.master_volume = v));
            }}
          />
          <span class="faint num">{Math.round(config.master_volume * 100)}</span
          >
          <label class="switch">
            <input
              type="checkbox"
              checked={config.mute}
              disabled={saving}
              onchange={(e) => {
                const m = e.currentTarget.checked;
                save((c) => (c.mute = m));
              }}
            />
            <span>Mute</span>
          </label>
        </div>
      </section>
    </div>

    <footer>
      <button class="ghost" onclick={onmore}>
        <Icon name="sliders" size={15} /> Sounds per grade…
      </button>
      <span class="spacer"></span>
      <button onclick={onclose}>Done</button>
    </footer>
  </div>
</div>

<style>
  .panel {
    width: min(720px, 95vw);
    max-height: 92vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    padding: 1.3rem 1.6rem 1rem;
    border-bottom: 1px solid var(--line);
  }
  header > div {
    flex: 1;
  }
  h2 {
    font-size: 1.8rem;
    line-height: 1.1;
  }
  .body {
    overflow-y: auto;
    padding: 0.4rem 1.6rem 1.2rem;
  }
  section {
    padding: 1.1rem 0 0.6rem;
  }
  section + section {
    border-top: 1px solid var(--line);
  }
  h3 {
    font-size: 1.25rem;
    margin-bottom: 0.7rem;
  }
  h3 .sub {
    font-family: var(--sans);
    font-size: 11.5px;
    margin-left: 0.5rem;
  }
  .note {
    font-size: 11.5px;
    margin-top: 0.6rem;
  }

  .sets {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(12.5rem, 1fr));
    gap: 0.5rem;
  }
  .card {
    position: relative;
    border: 1px solid var(--line-2);
    border-radius: var(--radius-sm);
    background: var(--ink-1);
    transition:
      border-color 0.2s var(--ease),
      background 0.2s var(--ease);
  }
  .card.on {
    border-color: var(--gold);
    background: var(--gold-soft);
  }
  .card .pick {
    display: grid;
    gap: 0.2rem;
    width: 100%;
    text-align: left;
    padding: 0.7rem 2.6rem 0.75rem 0.85rem;
    border: none;
    background: none;
  }
  .card strong {
    font-family: var(--serif);
    font-size: 1.1rem;
    font-weight: 500;
  }
  .card.on strong {
    color: var(--gold-2);
  }
  .card span {
    font-size: 11.5px;
    line-height: 1.35;
    color: var(--paper-3);
  }
  .card .listen {
    position: absolute;
    top: 0.55rem;
    right: 0.55rem;
  }

  .listen {
    display: inline-grid;
    place-items: center;
    width: 1.75rem;
    height: 1.75rem;
    padding: 0;
    border-radius: 50%;
    border: 1px solid var(--line-2);
    background: var(--ink-2);
    color: var(--paper-2);
  }
  .listen:hover:not(:disabled),
  .listen.playing {
    border-color: var(--gold);
    color: var(--gold-2);
  }

  .switch {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    color: var(--paper-2);
    margin-bottom: 0.6rem;
  }
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    transition: opacity 0.2s var(--ease);
  }
  .choices.off {
    opacity: 0.5;
  }
  .choice {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.2rem 0.25rem 0.2rem 0.2rem;
    border: 1px solid var(--line-2);
    border-radius: 999px;
    background: var(--ink-1);
  }
  .choice.on {
    border-color: var(--gold);
    background: var(--gold-soft);
  }
  .choice .pick {
    border: none;
    background: none;
    padding: 0.25rem 0.55rem;
    border-radius: 999px;
  }
  .choice.on .pick {
    color: var(--gold-2);
  }
  .choice .listen {
    width: 1.5rem;
    height: 1.5rem;
  }

  .volume {
    display: flex;
    align-items: center;
    gap: 0.8rem;
  }
  .volume input[type="range"] {
    width: 14rem;
  }
  .volume .switch {
    margin: 0 0 0 auto;
  }
  .num {
    min-width: 2ch;
    font-variant-numeric: tabular-nums;
  }

  footer {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.9rem 1.6rem;
    border-top: 1px solid var(--line);
  }
  .spacer {
    flex: 1;
  }
</style>
