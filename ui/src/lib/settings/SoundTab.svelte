<script lang="ts">
  // Settings → Sound: everything you hear. Volume, the sound set, and which
  // sounds play: the stone, one per grade, the urgent move, the heartbeat.
  // When Kiai reacts and what it shows is under Settings → Feedback.
  // Every change is saved at once.
  import { api } from "../api";
  import { GRADE_LABEL } from "../feedback/grades";
  import { playCue } from "../feedback/sounds";
  import { gradeColor } from "../theme/prefs.svelte";
  import Icon from "../ui/Icon.svelte";
  import SoundSelect from "./SoundSelect.svelte";
  import {
    GRADES,
    type AppInfo,
    type Cue,
    type FeedbackConfig,
    type Grade,
    type SoundSet,
  } from "../types";
  import { HEARTBEATS, SOUND_SETS, type SetSounds } from "./soundList";

  type Props = {
    config: FeedbackConfig;
    info: AppInfo;
    save: (change: (c: FeedbackConfig) => void, custom?: boolean) => void;
    onpickfile: () => Promise<string | null>;
    onerror: (e: unknown) => void;
  };
  let { config, info, save, onpickfile, onerror }: Props = $props();

  const setSounds = (id: SoundSet): SetSounds =>
    info.soundSets.find((s) => s.id === id)?.sounds ?? {};
  let active = $derived(setSounds(config.sound_set));

  // ------------------------------------------------------------ listening
  let timers: ReturnType<typeof setTimeout>[] = [];
  let playing = $state<string | null>(null);

  function stop() {
    timers.forEach(clearTimeout);
    timers = [];
    playing = null;
  }

  function cue(sound: string): Cue {
    return {
      sound,
      pitch: 0,
      volume: Math.min(1, Math.max(config.master_volume, 0.3)),
      repeat: 1,
      visual: "none",
      color: "auto",
      badge: false,
    };
  }

  /** Plays `steps` ([seconds, file]) and marks `id` as playing meanwhile. */
  function sequence(id: string, steps: [number, string | null | undefined][]) {
    if (playing === id) return stop();
    stop();
    playing = id;
    let end = 0;
    for (const [t, s] of steps) {
      end = Math.max(end, t);
      if (s) timers.push(setTimeout(() => playCue(cue(s)), t * 1000));
    }
    timers.push(setTimeout(() => (playing = null), (end + 1.5) * 1000));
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

  /** The file a heartbeat choice plays in the active set. */
  const heartFile = (id: string) =>
    id === "heartbeat" ? active.heartbeat : id;

  $effect(() => stop);

  /** Grades below `min_grade` never sound (Feedback decides). */
  const reacts = (g: Grade) =>
    GRADES.indexOf(g) >= GRADES.indexOf(config.min_grade) &&
    config.mode !== "off";

  /** The set's sound for a grade; "good" has none and borrows "excellent". */
  const gradeRole = (g: Grade) => (info.setRoles.includes(g) ? g : "excellent");

  async function listen(g: Grade) {
    try {
      const c = await api.previewCue($state.snapshot(config), g);
      playCue({ ...c, visual: "none" });
    } catch (e) {
      onerror(e);
    }
  }

  /** `onchange` handler for a number input that writes `set`. */
  const num =
    (set: (c: FeedbackConfig, v: number) => void) =>
    (e: Event & { currentTarget: HTMLInputElement }) => {
      const v = Number(e.currentTarget.value);
      if (Number.isFinite(v)) save((c) => set(c, v));
    };
</script>

<section>
  <h3>Sound set</h3>
  <div class="sets" role="radiogroup" aria-label="Sound set">
    {#each SOUND_SETS as set (set.id)}
      {@const on = config.sound_set === set.id}
      <div class="set" class:on>
        <button
          class="pick"
          role="radio"
          aria-checked={on}
          onclick={() => !on && save((c) => (c.sound_set = set.id), false)}
        >
          <strong>{set.label}</strong>
          <small>{set.hint}</small>
        </button>
        <button
          class="icon listen"
          onclick={() => demoSet(set.id)}
          aria-label={playing === `set:${set.id}`
            ? "Stop"
            : `Listen to ${set.label}`}
          title="Listen to a short game"
          ><Icon
            name={playing === `set:${set.id}` ? "close" : "play"}
            size={14}
          /></button
        >
      </div>
    {/each}
  </div>
</section>

<section>
  <h3>Volume</h3>
  <div class="setting">
    <span>Volume</span>
    <span class="row">
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={config.master_volume}
        aria-label="Volume"
        onchange={(e) => {
          const v = Number(e.currentTarget.value);
          save((c) => (c.master_volume = v), false);
        }}
      />
      <span class="faint num pct">{Math.round(config.master_volume * 100)}</span
      >
    </span>
  </div>
  <label class="setting">
    <span>Mute everything</span>
    <input
      type="checkbox"
      checked={config.mute}
      onchange={(e) => {
        const m = e.currentTarget.checked;
        save((c) => (c.mute = m), false);
      }}
    />
  </label>
</section>

<section>
  <h3>What you hear</h3>
  <label class="setting">
    <span>Stone <small>Each time a stone is placed</small></span>
    <input
      type="checkbox"
      checked={config.stone.enabled}
      onchange={(e) => {
        const on = e.currentTarget.checked;
        save((c) => (c.stone.enabled = on));
      }}
    />
  </label>
  {#each GRADES as g (g)}
    {@const on = config.cues[g].sound !== "none"}
    <div class="setting" class:off={!reacts(g)}>
      <span>
        <span style:color={gradeColor(g, config.cues[g].color)}
          >{GRADE_LABEL[g]}</span
        >
        <small
          >{reacts(g)
            ? "After a move with this grade"
            : config.mode === "off"
              ? "Feedback is off (Settings → Feedback)"
              : `Feedback starts at ${GRADE_LABEL[config.min_grade]} (Settings → Feedback)`}</small
        >
      </span>
      <span class="row">
        <button
          class="icon"
          aria-label={`Listen to ${GRADE_LABEL[g]}`}
          disabled={!on}
          onclick={() => listen(g)}><Icon name="play" size={14} /></button
        >
        <input
          type="checkbox"
          checked={on}
          aria-label={`${GRADE_LABEL[g]} sound`}
          onchange={(e) => {
            const v = e.currentTarget.checked;
            save((c) => (c.cues[g].sound = v ? gradeRole(g) : "none"));
          }}
        />
      </span>
    </div>
  {/each}
  <label class="setting">
    <span
      >Urgent move <small>Before you move, when one move is clearly best</small
      ></span
    >
    <input
      type="checkbox"
      checked={config.urgent_cue.enabled}
      onchange={(e) => {
        const on = e.currentTarget.checked;
        save((c) => (c.urgent_cue.enabled = on));
      }}
    />
  </label>
  <label class="setting">
    <span>Heartbeat <small>Beats faster when you are losing</small></span>
    <input
      type="checkbox"
      checked={config.heartbeat.enabled}
      onchange={(e) => {
        const on = e.currentTarget.checked;
        save((c) => (c.heartbeat.enabled = on));
      }}
    />
  </label>
</section>

<details>
  <summary>Advanced</summary>
  <div class="advanced">
    <div class="setting" class:off={!config.stone.enabled}>
      <span>Stone sound</span>
      <span class="row">
        <SoundSelect
          value={config.stone.sound}
          sounds={info.sounds}
          roles={info.setRoles}
          setSounds={active}
          aliases={info.soundAliases}
          volume={config.stone.volume}
          {onpickfile}
          onchange={(v) => save((c) => (c.stone.sound = v))}
        />
      </span>
    </div>
    <div class="setting" class:off={!config.stone.enabled}>
      <span>Stone volume</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={config.stone.volume}
        aria-label="Stone volume"
        onchange={(e) => {
          const v = Number(e.currentTarget.value);
          save((c) => (c.stone.volume = v));
        }}
      />
    </div>
    <div class="grades">
      <div class="ghead faint small">
        <span>Grade</span><span>Sound</span><span>Volume</span><span
          title="Pitch in semitones">Pitch</span
        ><span title="How often it plays">Beats</span>
      </div>
      {#each GRADES as g (g)}
        {@const c = config.cues[g]}
        <div class="grow" class:off={!reacts(g) || c.sound === "none"}>
          <span style:color={gradeColor(g, c.color)}>{GRADE_LABEL[g]}</span>
          <SoundSelect
            value={c.sound}
            sounds={info.sounds}
            roles={info.setRoles}
            setSounds={active}
            aliases={info.soundAliases}
            volume={c.volume}
            {onpickfile}
            listen={false}
            onchange={(v) => save((x) => (x.cues[g].sound = v))}
          />
          <input
            type="range"
            min="0"
            max="1"
            step="0.05"
            value={c.volume}
            aria-label={`${GRADE_LABEL[g]} volume`}
            onchange={num((x, v) => (x.cues[g].volume = v))}
          />
          <input
            type="number"
            min="-24"
            max="24"
            value={c.pitch}
            aria-label={`${GRADE_LABEL[g]} pitch`}
            onchange={num((x, v) => (x.cues[g].pitch = v))}
          />
          <input
            type="number"
            min="0"
            max="5"
            value={c.repeat}
            aria-label={`${GRADE_LABEL[g]} beats`}
            onchange={num((x, v) => (x.cues[g].repeat = v))}
          />
        </div>
      {/each}
    </div>
    <div class="setting" class:off={!config.heartbeat.enabled}>
      <span>Heartbeat</span>
      <span class="row">
        <select
          value={config.heartbeat.sound}
          aria-label="Heartbeat sound"
          onchange={(e) => {
            const v = e.currentTarget.value;
            save((c) => (c.heartbeat.sound = v));
          }}
        >
          <option value="heartbeat">From the sound set</option>
          {#each HEARTBEATS as h (h.id)}
            <option value={h.id}>{h.label} · {h.hint}</option>
          {/each}
          {#if config.heartbeat.sound !== "heartbeat" && !HEARTBEATS.some((h) => h.id === config.heartbeat.sound)}
            <option value={config.heartbeat.sound}
              >{config.heartbeat.sound.split(/[\\/]/).pop()}</option
            >
          {/if}
        </select>
        <button
          class="icon"
          aria-label="Listen to the heartbeat"
          disabled={!heartFile(config.heartbeat.sound)}
          onclick={() =>
            sequence(
              "hb",
              [0, 1, 2, 3, 4, 5].map((i) => [
                i,
                heartFile(config.heartbeat.sound),
              ]),
            )}
          ><Icon name={playing === "hb" ? "close" : "play"} size={14} /></button
        >
      </span>
    </div>
    <div class="setting" class:off={!config.heartbeat.enabled}>
      <span>Heartbeat volume</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={config.heartbeat.volume}
        aria-label="Heartbeat volume"
        onchange={(e) => {
          const v = Number(e.currentTarget.value);
          save((c) => (c.heartbeat.volume = v));
        }}
      />
    </div>
    <div class="setting" class:off={!config.heartbeat.enabled}>
      <span>Beats per minute <small>slowest · calm · fastest</small></span>
      <span class="row">
        {#each ["min_bpm", "base_bpm", "max_bpm"] as const as k (k)}
          <input
            type="number"
            min="20"
            max="200"
            value={config.heartbeat[k]}
            aria-label={k.replace("_", " ")}
            onchange={(e) => {
              const v = Number(e.currentTarget.value);
              save((c) => (c.heartbeat[k] = v));
            }}
          />
        {/each}
      </span>
    </div>
    <div class="setting" class:off={!config.urgent_cue.enabled}>
      <span>Urgent-move sound</span>
      <SoundSelect
        value={config.urgent_cue.sound}
        sounds={info.sounds}
        roles={info.setRoles}
        setSounds={active}
        aliases={info.soundAliases}
        volume={config.urgent_cue.volume}
        {onpickfile}
        onchange={(v) => save((c) => (c.urgent_cue.sound = v))}
      />
    </div>
    <div class="setting" class:off={!config.urgent_cue.enabled}>
      <span>Urgent when the best move leads by <small>points</small></span>
      <input
        type="number"
        min="0.5"
        step="0.5"
        value={config.urgent_gap}
        aria-label="Urgent gap in points"
        onchange={(e) => {
          const v = Number(e.currentTarget.value);
          save((c) => (c.urgent_gap = v));
        }}
      />
    </div>
  </div>
</details>

<style>
  section {
    display: flex;
    flex-direction: column;
  }
  h3 {
    margin-bottom: 8px;
  }
  .sets {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 8px;
  }
  .set {
    display: flex;
    align-items: stretch;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
  .set.on {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .pick {
    flex: 1;
    height: auto;
    padding: 10px 12px;
    border: none;
    background: none;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    text-align: left;
    white-space: normal;
  }
  .pick small {
    color: var(--text-3);
    font-size: var(--fs-xs);
    font-weight: 400;
    line-height: 1.4;
  }
  .listen {
    align-self: center;
    margin-right: 4px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pct {
    width: 2.5em;
    text-align: right;
  }
  .setting input[type="range"] {
    max-width: 14rem;
  }
  .advanced {
    padding-bottom: 8px;
  }
  .advanced input[type="number"] {
    width: 4.5rem;
  }
  .grades {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 8px 0 16px;
    overflow-x: auto;
  }
  .ghead,
  .grow {
    display: grid;
    grid-template-columns: 6.5rem minmax(8rem, 1fr) 5rem 3.25rem 3.25rem;
    gap: 8px;
    align-items: center;
  }
  .grow.off {
    opacity: 0.5;
  }
  .grow input[type="number"] {
    width: 100%;
    padding: 0 6px;
  }
  .grow :global(select) {
    width: 100%;
  }
</style>
