<script lang="ts">
  import { api } from "../api";
  import { GRADE_LABEL } from "../feedback/grades";
  import { playCue } from "../feedback/sounds";
  import SoundSelect from "./SoundSelect.svelte";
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
    aliases: Record<string, string>;
  };
  let { config, onsaved, onclose, onpickfile, sounds, aliases }: Props =
    $props();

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
  const MODES: { id: Mode; label: string }[] = [
    { id: "instant", label: "Instant: right after your move" },
    { id: "delayed", label: "Delayed: after KataGo's reply" },
    { id: "teaching", label: "Teaching: take back bad moves" },
    { id: "off", label: "Off: no feedback" },
  ];
  const VISUALS = ["none", "dot", "ring", "flash"] as const;

  /** Any manual edit turns the config into a custom one. */
  function edited() {
    draft.preset = "custom";
  }

  async function loadPreset(p: Preset) {
    if (p === "custom") return;
    try {
      draft = await api.feedbackPreset(p);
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
  <div class="panel" role="dialog" aria-label="Feedback settings">
    <header>
      <h2>Feedback settings</h2>
      <button class="x" onclick={onclose} aria-label="Close">✕</button>
    </header>

    <div class="grid2">
      <label
        >Preset
        <select
          value={draft.preset}
          onchange={(e) => loadPreset(e.currentTarget.value as Preset)}
        >
          {#each PRESETS as p (p)}<option value={p}>{p}</option>{/each}
        </select>
      </label>
      <label
        >Mode
        <select bind:value={draft.mode} onchange={edited}>
          {#each MODES as m (m.id)}<option value={m.id}>{m.label}</option
            >{/each}
        </select>
      </label>
      <label
        >Signal from grade
        <select bind:value={draft.min_grade} onchange={edited}>
          {#each GRADES as g (g)}<option value={g}
              >{GRADE_LABEL[g]} and worse</option
            >{/each}
        </select>
      </label>
      <label
        >Teaching undoes
        <select bind:value={draft.teaching_undo_from} onchange={edited}>
          {#each GRADES.slice(3) as g (g)}<option value={g}
              >{GRADE_LABEL[g]} and worse</option
            >{/each}
        </select>
      </label>
      <label
        >Master volume
        <input
          type="range"
          min="0"
          max="1"
          step="0.05"
          bind:value={draft.master_volume}
          oninput={edited}
        />
      </label>
      <label
        >Mute
        <input type="checkbox" bind:checked={draft.mute} onchange={edited} />
      </label>
      <label
        >Signal timing
        <select bind:value={draft.fire_on} onchange={edited}>
          <option value="final">When the analysis is final</option>
          <option value="provisional">As fast as possible</option>
        </select>
      </label>
      <label
        >Max wait (ms)
        <input
          type="number"
          min="0"
          step="100"
          bind:value={draft.max_wait_ms}
          oninput={edited}
        />
      </label>
    </div>

    <h3>Signal per grade</h3>
    <table>
      <thead>
        <tr>
          <th>Grade</th><th>Sound</th><th>Pitch</th><th>Vol.</th><th>Beats</th
          ><th>Visual</th><th>Color</th><th>Badge</th><th></th>
        </tr>
      </thead>
      <tbody>
        {#each GRADES as g (g)}
          {@const c = draft.cues[g]}
          <tr
            class:inactive={GRADES.indexOf(g) < GRADES.indexOf(draft.min_grade)}
          >
            <td style:color={c.color}>{GRADE_LABEL[g]}</td>
            <td>
              <SoundSelect
                value={c.sound}
                {sounds}
                {aliases}
                volume={c.volume}
                {onpickfile}
                onchange={(v) => {
                  c.sound = v;
                  edited();
                }}
              />
            </td>
            <td
              ><input
                type="number"
                min="-24"
                max="24"
                bind:value={c.pitch}
                oninput={edited}
              /></td
            >
            <td
              ><input
                type="range"
                min="0"
                max="1"
                step="0.05"
                bind:value={c.volume}
                oninput={edited}
              /></td
            >
            <td
              ><input
                type="number"
                min="0"
                max="5"
                bind:value={c.repeat}
                oninput={edited}
              /></td
            >
            <td>
              <select bind:value={c.visual} onchange={edited}>
                {#each VISUALS as v (v)}<option value={v}>{v}</option>{/each}
              </select>
            </td>
            <td><input type="color" bind:value={c.color} oninput={edited} /></td
            >
            <td
              ><input
                type="checkbox"
                bind:checked={c.badge}
                onchange={edited}
              /></td
            >
            <td
              ><button
                class="play"
                onclick={() => preview(g)}
                aria-label="Preview">▶</button
              ></td
            >
          </tr>
        {/each}
      </tbody>
    </table>

    <h3>Point-loss thresholds (19×19; smaller boards scale down)</h3>
    <div class="grid4">
      {#each ["excellent", "good", "inaccuracy", "mistake"] as const as k (k)}
        <label
          >{GRADE_LABEL[k]} &lt;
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

    <h3>Intuition signals</h3>
    <div class="grid2">
      <label
        >Urgent-move cue
        <input
          type="checkbox"
          bind:checked={draft.urgent_cue.enabled}
          onchange={edited}
        />
      </label>
      <label
        >Heartbeat
        <input
          type="checkbox"
          bind:checked={draft.heartbeat.enabled}
          onchange={edited}
        />
      </label>
      <label
        >Urgent-move sound
        <SoundSelect
          value={draft.urgent_cue.sound}
          {sounds}
          {aliases}
          volume={draft.urgent_cue.volume}
          {onpickfile}
          onchange={(v) => {
            draft.urgent_cue.sound = v;
            edited();
          }}
        />
      </label>
      <label
        >Heartbeat sound
        <SoundSelect
          value={draft.heartbeat.sound}
          {sounds}
          {aliases}
          volume={draft.heartbeat.volume}
          {onpickfile}
          onchange={(v) => {
            draft.heartbeat.sound = v;
            edited();
          }}
        />
      </label>
      <label
        >Urgent gap (points)
        <input
          type="number"
          min="0.5"
          step="0.5"
          bind:value={draft.urgent_gap}
          oninput={edited}
        />
      </label>
      <label
        >Heartbeat bpm (min / base / max)
        <span class="bpm">
          <input
            type="number"
            bind:value={draft.heartbeat.min_bpm}
            oninput={edited}
          />
          <input
            type="number"
            bind:value={draft.heartbeat.base_bpm}
            oninput={edited}
          />
          <input
            type="number"
            bind:value={draft.heartbeat.max_bpm}
            oninput={edited}
          />
        </span>
      </label>
      <label
        >Heartbeat volume
        <input
          type="range"
          min="0"
          max="1"
          step="0.05"
          bind:value={draft.heartbeat.volume}
          oninput={edited}
        />
      </label>
    </div>

    <h3>Stones</h3>
    <div class="grid2">
      <label
        >Sound when a stone is placed
        <input
          type="checkbox"
          bind:checked={draft.stone.enabled}
          onchange={edited}
        />
      </label>
      <label
        >Stone sound
        <SoundSelect
          value={draft.stone.sound}
          {sounds}
          {aliases}
          volume={draft.stone.volume}
          {onpickfile}
          onchange={(v) => {
            draft.stone.sound = v;
            edited();
          }}
        />
      </label>
      <label
        >Stone volume
        <input
          type="range"
          min="0"
          max="1"
          step="0.05"
          bind:value={draft.stone.volume}
          oninput={edited}
        />
      </label>
    </div>

    {#if error}<p class="error">{error}</p>{/if}

    <footer>
      <button onclick={onclose}>Cancel</button>
      <button class="primary" onclick={save} disabled={saving}>Save</button>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.55);
    display: grid;
    place-items: center;
    z-index: 10;
  }
  .panel {
    background: #26221e;
    border: 1px solid #3a342d;
    border-radius: 10px;
    width: min(860px, 95vw);
    max-height: 92vh;
    overflow-y: auto;
    padding: 1rem 1.2rem;
  }
  header,
  footer {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  footer {
    justify-content: flex-end;
    margin-top: 1rem;
  }
  h2 {
    margin: 0;
    flex: 1;
  }
  h3 {
    font-size: 0.95rem;
    margin: 1.1rem 0 0.4rem;
    color: #d9a441;
  }
  .grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.4rem 1.2rem;
  }
  .grid4 {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 0.4rem 1rem;
  }
  label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.88rem;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  th {
    text-align: left;
    color: #a59a88;
    font-weight: 500;
  }
  td {
    padding: 0.2rem 0.25rem;
  }
  tr.inactive td:first-child {
    opacity: 0.45;
  }
  input[type="number"] {
    width: 4rem;
  }
  input[type="range"] {
    width: 5rem;
  }
  .bpm input {
    width: 3.2rem;
  }
  input,
  select,
  button {
    background: #3a342d;
    color: inherit;
    border: 1px solid #554c42;
    border-radius: 4px;
    padding: 0.2rem 0.35rem;
  }
  input[type="color"] {
    padding: 0;
    width: 2.2rem;
    height: 1.6rem;
  }
  button {
    cursor: pointer;
    padding: 0.4rem 0.9rem;
  }
  button.primary {
    background: #d9a441;
    color: #1e1b18;
    font-weight: 700;
  }
  button.x,
  button.play {
    padding: 0.15rem 0.5rem;
  }
  .error {
    color: #e74c3c;
    white-space: pre-wrap;
  }
</style>
