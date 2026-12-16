<script lang="ts">
  import { api } from "../api";
  import { GRADE_LABEL } from "../feedback/grades";
  import { playCue } from "../feedback/sounds";
  import SoundSelect from "./SoundSelect.svelte";
  import { SOUND_SETS } from "./soundList";
  import Icon from "../ui/Icon.svelte";
  import {
    GRADES,
    type FeedbackConfig,
    type Grade,
    type Mode,
    type Preset,
  } from "../types";

  type Props = {
    config: FeedbackConfig;
    onsaved: (c: FeedbackConfig) => void;
    onclose: () => void;
    onpickfile: () => Promise<string | null>;
    /** Built-in sound names and their short-name aliases (from AppInfo). */
    sounds: string[];
    kiaiSounds: string[];
    cosmosSounds: string[];
    aliases: Record<string, string>;
  };
  let {
    config,
    onsaved,
    onclose,
    onpickfile,
    sounds,
    kiaiSounds,
    cosmosSounds,
    aliases,
  }: Props = $props();

  // Edit a deep copy; nothing changes until "Save".
  // svelte-ignore state_referenced_locally
  let draft = $state<FeedbackConfig>(structuredClone($state.snapshot(config)));
  let error = $state<string | null>(null);
  let saving = $state(false);

  const PRESETS: Preset[] = [
    "coach",
    "full",
    "minimal",
    "intuition",
    "silent",
    "custom",
  ];
  const MODES: { id: Mode; label: string; hint: string }[] = [
    { id: "instant", label: "Instant", hint: "Right after your move" },
    { id: "delayed", label: "Delayed", hint: "After KataGo's reply" },
    { id: "teaching", label: "Teaching", hint: "Bad moves are taken back" },
    { id: "off", label: "Off", hint: "No feedback" },
  ];
  const VISUALS = ["none", "dot", "ring", "flash"] as const;

  /** Any manual edit turns the config into a custom one. */
  function edited() {
    draft.preset = "custom";
  }

  async function loadPreset(p: Preset) {
    if (p === "custom") return;
    try {
      // The sound set is a taste, not part of a preset: keep it.
      const soundSet = draft.sound_set;
      draft = await api.feedbackPreset(p);
      draft.sound_set = soundSet;
    } catch (e) {
      error = String(e);
    }
  }

  async function preview(g: Grade) {
    try {
      const cue = await api.previewCue($state.snapshot(draft), g);
      playCue(cue);
    } catch (e) {
      error = String(e);
    }
  }

  async function save() {
    saving = true;
    error = null;
    try {
      onsaved(await api.saveFeedbackConfig($state.snapshot(draft)));
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }
</script>

<div
  class="backdrop"
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && onclose()}
>
  <div class="dialog panel" role="dialog" aria-label="Feedback settings">
    <header>
      <div>
        <span class="eyebrow">Settings</span>
        <h2>Feedback</h2>
      </div>
      <select
        class="preset"
        value={draft.preset}
        onchange={(e) => loadPreset(e.currentTarget.value as Preset)}
        aria-label="Preset"
      >
        {#each PRESETS as p (p)}<option value={p}
            >{p.charAt(0).toUpperCase() + p.slice(1)}</option
          >{/each}
      </select>
      <button class="icon" onclick={onclose} aria-label="Close"
        ><Icon name="close" size={18} /></button
      >
    </header>

    <div class="body">
      <section>
        <h3>When</h3>
        <div class="modes" role="radiogroup" aria-label="Mode">
          {#each MODES as m (m.id)}
            <button
              class="mode"
              role="radio"
              aria-checked={draft.mode === m.id}
              onclick={() => {
                draft.mode = m.id;
                edited();
              }}
            >
              <strong>{m.label}</strong>
              <span>{m.hint}</span>
            </button>
          {/each}
        </div>
        <div class="rows">
          <label class="row"
            ><span>Signal from grade</span>
            <select bind:value={draft.min_grade} onchange={edited}>
              {#each GRADES as g (g)}<option value={g}
                  >{GRADE_LABEL[g]} and worse</option
                >{/each}
            </select>
          </label>
          <label class="row"
            ><span>Timing</span>
            <select bind:value={draft.fire_on} onchange={edited}>
              <option value="final">When the analysis is final</option>
              <option value="provisional">As fast as possible</option>
            </select>
          </label>
          <label class="row"
            ><span>Wait at most <i class="faint">ms</i></span>
            <input
              type="number"
              min="0"
              step="100"
              bind:value={draft.max_wait_ms}
              oninput={edited}
            />
          </label>
          {#if draft.mode === "teaching"}
            <label class="row"
              ><span>Teaching takes back</span>
              <select bind:value={draft.teaching_undo_from} onchange={edited}>
                {#each GRADES.slice(3) as g (g)}<option value={g}
                    >{GRADE_LABEL[g]} and worse</option
                  >{/each}
              </select>
            </label>
          {/if}
        </div>
      </section>

      <section>
        <h3>Sound</h3>
        <div class="rows">
          <div class="row">
            <span>Sound set</span>
            <span class="segmented" role="group" aria-label="Sound set">
              {#each SOUND_SETS as set (set.id)}
                <button
                  type="button"
                  aria-pressed={draft.sound_set === set.id}
                  title={set.hint}
                  onclick={() => (draft.sound_set = set.id)}>{set.label}</button
                >
              {/each}
            </span>
          </div>
          <label class="row"
            ><span>Master volume</span>
            <span class="ctl">
              <input
                type="range"
                min="0"
                max="1"
                step="0.05"
                bind:value={draft.master_volume}
                oninput={edited}
              />
              <span class="faint num pct"
                >{Math.round(draft.master_volume * 100)}</span
              >
            </span>
          </label>
          <label class="row"
            ><span>Mute</span>
            <input
              type="checkbox"
              bind:checked={draft.mute}
              onchange={edited}
            />
          </label>
          <label class="row"
            ><span>Stone sound</span>
            <span class="ctl">
              <SoundSelect
                value={draft.stone.sound}
                {sounds}
                {kiaiSounds}
                {cosmosSounds}
                cosmos={draft.sound_set === "cosmos"}
                {aliases}
                volume={draft.stone.volume}
                {onpickfile}
                onchange={(v) => {
                  draft.stone.sound = v;
                  edited();
                }}
              />
              <input
                type="range"
                min="0"
                max="1"
                step="0.05"
                bind:value={draft.stone.volume}
                oninput={edited}
                aria-label="Stone volume"
              />
              <input
                type="checkbox"
                bind:checked={draft.stone.enabled}
                onchange={edited}
                aria-label="Stone sound on"
              />
            </span>
          </label>
        </div>
      </section>

      <section>
        <h3>Signal per grade</h3>
        <div class="grades">
          <div class="ghead faint">
            <span></span><span>Sound</span><span>Volume</span><span
              title="Pitch in semitones">Pitch</span
            ><span>Beats</span><span>Marker</span><span>Badge</span>
          </div>
          {#each GRADES as g (g)}
            {@const c = draft.cues[g]}
            <div
              class="grow"
              class:inactive={GRADES.indexOf(g) <
                GRADES.indexOf(draft.min_grade)}
            >
              <span class="gname">
                <input
                  type="color"
                  bind:value={c.color}
                  oninput={edited}
                  aria-label={`${GRADE_LABEL[g]} colour`}
                />
                <span style:color={c.color}>{GRADE_LABEL[g]}</span>
              </span>
              <span class="sound">
                <SoundSelect
                  value={c.sound}
                  {sounds}
                  {kiaiSounds}
                  {cosmosSounds}
                  cosmos={draft.sound_set === "cosmos"}
                  {aliases}
                  volume={c.volume}
                  {onpickfile}
                  listen={false}
                  onchange={(v) => {
                    c.sound = v;
                    edited();
                  }}
                />
              </span>
              <input
                type="range"
                min="0"
                max="1"
                step="0.05"
                bind:value={c.volume}
                oninput={edited}
                aria-label="Volume"
              />
              <input
                type="number"
                min="-24"
                max="24"
                bind:value={c.pitch}
                oninput={edited}
                aria-label="Pitch"
              />
              <input
                type="number"
                min="0"
                max="5"
                bind:value={c.repeat}
                oninput={edited}
                aria-label="Beats"
              />
              <select
                bind:value={c.visual}
                onchange={edited}
                aria-label="Marker"
              >
                {#each VISUALS as v (v)}<option value={v}>{v}</option>{/each}
              </select>
              <span class="badge">
                <input
                  type="checkbox"
                  bind:checked={c.badge}
                  onchange={edited}
                  aria-label="Badge"
                />
                <button
                  class="icon"
                  onclick={() => preview(g)}
                  title="Preview"
                  aria-label="Preview"><Icon name="volume" size={15} /></button
                >
              </span>
            </div>
          {/each}
        </div>
      </section>

      <section>
        <h3>
          Thresholds <span class="faint sub"
            >points lost, 19×19 · smaller boards scale down</span
          >
        </h3>
        <div class="thresholds">
          {#each ["excellent", "good", "inaccuracy", "mistake"] as const as k (k)}
            <label>
              <span style:color={draft.cues[k].color}>{GRADE_LABEL[k]}</span>
              <span class="faint">below</span>
              <input
                type="number"
                min="0.1"
                step="0.5"
                bind:value={draft.thresholds[k]}
                oninput={edited}
              />
            </label>
          {/each}
        </div>
      </section>

      <section>
        <h3>Intuition</h3>
        <div class="rows">
          <label class="row"
            ><span
              >Urgent-move cue <i class="faint"
                >plays before you move when one move is clearly best</i
              ></span
            >
            <input
              type="checkbox"
              bind:checked={draft.urgent_cue.enabled}
              onchange={edited}
            />
          </label>
          <label class="row" class:off={!draft.urgent_cue.enabled}
            ><span>Urgent sound</span>
            <span class="ctl">
              <SoundSelect
                value={draft.urgent_cue.sound}
                {sounds}
                {kiaiSounds}
                {cosmosSounds}
                cosmos={draft.sound_set === "cosmos"}
                {aliases}
                volume={draft.urgent_cue.volume}
                {onpickfile}
                onchange={(v) => {
                  draft.urgent_cue.sound = v;
                  edited();
                }}
              />
            </span>
          </label>
          <label class="row" class:off={!draft.urgent_cue.enabled}
            ><span
              >Urgent when the best move leads by <i class="faint">points</i
              ></span
            >
            <input
              type="number"
              min="0.5"
              step="0.5"
              bind:value={draft.urgent_gap}
              oninput={edited}
            />
          </label>
          <label class="row"
            ><span
              >Heartbeat <i class="faint">beats faster when you are losing</i
              ></span
            >
            <input
              type="checkbox"
              bind:checked={draft.heartbeat.enabled}
              onchange={edited}
            />
          </label>
          <label class="row" class:off={!draft.heartbeat.enabled}
            ><span>Heartbeat sound</span>
            <span class="ctl">
              <SoundSelect
                value={draft.heartbeat.sound}
                {sounds}
                {kiaiSounds}
                {cosmosSounds}
                cosmos={draft.sound_set === "cosmos"}
                {aliases}
                volume={draft.heartbeat.volume}
                {onpickfile}
                onchange={(v) => {
                  draft.heartbeat.sound = v;
                  edited();
                }}
              />
              <input
                type="range"
                min="0"
                max="1"
                step="0.05"
                bind:value={draft.heartbeat.volume}
                oninput={edited}
                aria-label="Heartbeat volume"
              />
            </span>
          </label>
          <label class="row" class:off={!draft.heartbeat.enabled}
            ><span>Beats per minute <i class="faint">min · base · max</i></span>
            <span class="ctl bpm">
              <input
                type="number"
                bind:value={draft.heartbeat.min_bpm}
                oninput={edited}
                aria-label="Minimum bpm"
              />
              <input
                type="number"
                bind:value={draft.heartbeat.base_bpm}
                oninput={edited}
                aria-label="Base bpm"
              />
              <input
                type="number"
                bind:value={draft.heartbeat.max_bpm}
                oninput={edited}
                aria-label="Maximum bpm"
              />
            </span>
          </label>
        </div>
      </section>
    </div>

    {#if error}<p class="error">{error}</p>{/if}

    <footer>
      <button class="ghost" onclick={onclose}>Cancel</button>
      <button class="primary" onclick={save} disabled={saving}>Save</button>
    </footer>
  </div>
</div>

<style>
  .panel {
    width: min(900px, 95vw);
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
  .preset {
    min-width: 9rem;
  }
  .body {
    overflow-y: auto;
    padding: 0.4rem 1.6rem 1.2rem;
  }
  section {
    padding: 1.1rem 0 0.4rem;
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
  i.faint {
    font-style: normal;
    font-size: 11.5px;
    margin-left: 0.3rem;
  }

  .modes {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 0.5rem;
    margin-bottom: 0.6rem;
  }
  .mode {
    display: grid;
    gap: 0.1rem;
    text-align: left;
    padding: 0.6rem 0.75rem;
    border-radius: var(--radius-sm);
    background: var(--ink-1);
  }
  .mode strong {
    font-weight: 600;
  }
  .mode span {
    font-size: 11.5px;
    color: var(--paper-3);
  }
  .mode[aria-checked="true"] {
    border-color: var(--gold);
    background: var(--gold-soft);
  }

  .rows {
    display: grid;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    min-height: 2.6rem;
    padding: 0.25rem 0;
    border-bottom: 1px solid var(--line);
  }
  .row:last-child {
    border-bottom: none;
  }
  .row > span:first-child {
    color: var(--paper-2);
  }
  .row.off {
    opacity: 0.45;
  }
  .ctl {
    display: inline-flex;
    align-items: center;
    gap: 0.7rem;
  }
  .ctl input[type="range"] {
    width: 6.5rem;
  }
  .pct {
    width: 2rem;
    text-align: right;
    font-size: 12px;
  }
  input[type="number"] {
    width: 4.2rem;
  }
  .bpm input {
    width: 3.6rem;
  }

  .grades {
    display: grid;
    gap: 0.1rem;
  }
  .ghead,
  .grow {
    display: grid;
    grid-template-columns:
      8.5rem minmax(0, 1fr)
      5.5rem 3.6rem 3.6rem 5.4rem 4.6rem;
    gap: 0.7rem;
    align-items: center;
  }
  .ghead {
    font-size: 10.5px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    padding-bottom: 0.3rem;
  }
  .grow {
    padding: 0.4rem 0;
    border-top: 1px solid var(--line);
  }
  .grow input[type="range"] {
    width: 100%;
  }
  .grow input[type="number"] {
    width: 100%;
  }
  .grow.inactive {
    opacity: 0.4;
  }
  .gname {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    font-family: var(--serif);
    font-size: 1.15rem;
  }
  .sound {
    min-width: 0;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
  }

  .thresholds {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 0.8rem;
  }
  .thresholds label {
    display: grid;
    gap: 0.25rem;
    font-size: 12.5px;
  }
  .thresholds label > span:first-child {
    font-family: var(--serif);
    font-size: 1.1rem;
  }
  .thresholds .faint {
    font-size: 11px;
  }
  .thresholds input {
    width: 100%;
  }

  .error {
    margin: 0;
    padding: 0.6rem 1.6rem;
    color: #ecc4bb;
    white-space: pre-wrap;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    padding: 0.9rem 1.6rem;
    border-top: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.12);
  }
  footer .primary {
    min-width: 7rem;
  }
</style>
