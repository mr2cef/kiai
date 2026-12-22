<script lang="ts">
  // Settings → Feedback: what Kiai shows about your moves. A preset up front,
  // KataGo's estimate on the play screen; mode, timing, marks per grade and
  // thresholds under "Advanced". What you hear is under Settings → Sound.
  // Every change is saved at once.
  import { api } from "../api";
  import { GRADE_LABEL } from "../feedback/grades";
  import { playCue } from "../feedback/sounds";
  import { gradeColor, prefs } from "../theme/prefs.svelte";
  import Icon from "../ui/Icon.svelte";
  import {
    GRADES,
    type AppInfo,
    type FeedbackConfig,
    type Grade,
    type Mode,
    type Preset,
  } from "../types";

  type Props = {
    config: FeedbackConfig;
    info: AppInfo;
    save: (change: (c: FeedbackConfig) => void, custom?: boolean) => void;
    onpreset: (p: Preset) => void;
    onerror: (e: unknown) => void;
    /** Goes to the Sound section. */
    onsounds: () => void;
  };
  let { config, save, onpreset, onerror, onsounds }: Props = $props();

  const PRESETS: { id: Preset; label: string; hint: string }[] = [
    {
      id: "coach",
      label: "Coach",
      hint: "Slips and mistakes get a mark and a sound.",
    },
    {
      id: "full",
      label: "Full",
      hint: "Every move, with praise for the good ones.",
    },
    {
      id: "minimal",
      label: "Minimal",
      hint: "Only mistakes and blunders, by sound.",
    },
    {
      id: "intuition",
      label: "Intuition",
      hint: "No marks: sounds, a heartbeat and the urgent-move cue.",
    },
    { id: "silent", label: "Silent", hint: "No feedback while you play." },
  ];

  const MODES: { id: Mode; label: string; hint: string }[] = [
    { id: "instant", label: "Instant", hint: "Right after your move." },
    { id: "delayed", label: "Delayed", hint: "After KataGo has replied." },
    {
      id: "teaching",
      label: "Teaching",
      hint: "Bad moves are taken back, so you can try again.",
    },
    { id: "off", label: "Off", hint: "No feedback while you play." },
  ];
  const VISUALS = [
    { id: "none", label: "None" },
    { id: "dot", label: "Dot" },
    { id: "ring", label: "Ring" },
    { id: "flash", label: "Flash" },
  ] as const;

  let ownColors = $derived(
    GRADES.some((g) => config.cues[g].color.startsWith("#")),
  );
  let modeHint = $derived(MODES.find((m) => m.id === config.mode)?.hint ?? "");

  async function preview(g: Grade) {
    try {
      playCue(await api.previewCue($state.snapshot(config), g));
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
  <h3>How Kiai reacts to your moves</h3>
  <div class="presets" role="radiogroup" aria-label="Preset">
    {#each PRESETS as p (p.id)}
      {@const on = config.preset === p.id}
      <button
        class="preset"
        class:on
        role="radio"
        aria-checked={on}
        onclick={() => !on && onpreset(p.id)}
      >
        <strong>{p.label}</strong>
        <small>{p.hint}</small>
      </button>
    {/each}
  </div>
  {#if config.preset === "custom"}
    <p class="faint small custom">
      You changed the details, so no preset is selected. Choosing one replaces
      your changes to marks and sounds.
    </p>
  {:else}
    <p class="faint small custom">A preset sets marks and sounds together.</p>
  {/if}
  <button class="quiet sounds" onclick={onsounds}
    >See the sounds of this preset →</button
  >
</section>

<section>
  <h3>KataGo's estimate</h3>
  <label class="setting">
    <span
      >Show who is ahead <small
        >A bar with the win chance and the lead in points, updated after each of
        your moves</small
      ></span
    >
    <input type="checkbox" bind:checked={prefs.showWinrate} />
  </label>
</section>

<details>
  <summary>Advanced</summary>
  <div class="advanced">
    <div class="block">
      <div class="setting">
        <span>When <small>{modeHint}</small></span>
        <div class="segmented" role="group" aria-label="Mode">
          {#each MODES as m (m.id)}
            <button
              aria-pressed={config.mode === m.id}
              onclick={() => save((c) => (c.mode = m.id))}>{m.label}</button
            >
          {/each}
        </div>
      </div>
      <label class="setting">
        <span>React from</span>
        <select
          value={config.min_grade}
          onchange={(e) => {
            const v = e.currentTarget.value as Grade;
            save((c) => (c.min_grade = v));
          }}
        >
          {#each GRADES as g (g)}<option value={g}
              >{GRADE_LABEL[g]} and worse</option
            >{/each}
        </select>
      </label>
      {#if config.mode === "teaching"}
        <label class="setting">
          <span>Take back from</span>
          <select
            value={config.teaching_undo_from}
            onchange={(e) => {
              const v = e.currentTarget.value as Grade;
              save((c) => (c.teaching_undo_from = v));
            }}
          >
            {#each GRADES.slice(3) as g (g)}<option value={g}
                >{GRADE_LABEL[g]} and worse</option
              >{/each}
          </select>
        </label>
      {/if}
      {#if config.mode === "instant"}
        <label class="setting">
          <span>Timing</span>
          <select
            value={config.fire_on}
            onchange={(e) => {
              const v = e.currentTarget.value as "final" | "provisional";
              save((c) => (c.fire_on = v));
            }}
          >
            <option value="final">When the analysis is final</option>
            <option value="provisional">As fast as possible</option>
          </select>
        </label>
        <label class="setting">
          <span
            >Wait at most <small>milliseconds, then use a first guess</small
            ></span
          >
          <input
            type="number"
            min="0"
            step="100"
            value={config.max_wait_ms}
            onchange={num((c, v) => (c.max_wait_ms = v))}
          />
        </label>
      {/if}
    </div>

    <div class="block">
      <h3>Marks per grade</h3>
      <div class="grades">
        <div class="ghead faint small">
          <span>Grade</span><span>Mark on the stone</span><span
            >Note in the panel</span
          ><span></span>
        </div>
        {#each GRADES as g (g)}
          {@const c = config.cues[g]}
          {@const color = gradeColor(g, c.color)}
          <div
            class="grow"
            class:inactive={GRADES.indexOf(g) <
              GRADES.indexOf(config.min_grade)}
          >
            <span class="gname">
              <input
                type="color"
                value={color}
                aria-label={`${GRADE_LABEL[g]} color`}
                onchange={(e) => {
                  const v = e.currentTarget.value;
                  save((x) => (x.cues[g].color = v));
                }}
              />
              <span style:color>{GRADE_LABEL[g]}</span>
            </span>
            <select
              value={c.visual}
              aria-label={`${GRADE_LABEL[g]} mark`}
              onchange={(e) => {
                const v = e.currentTarget
                  .value as (typeof VISUALS)[number]["id"];
                save((x) => (x.cues[g].visual = v));
              }}
            >
              {#each VISUALS as v (v.id)}<option value={v.id}>{v.label}</option
                >{/each}
            </select>
            <input
              type="checkbox"
              checked={c.badge}
              aria-label={`${GRADE_LABEL[g]}: show the grade in the panel`}
              onchange={(e) => {
                const v = e.currentTarget.checked;
                save((x) => (x.cues[g].badge = v));
              }}
            />
            <button
              class="icon"
              onclick={() => preview(g)}
              aria-label={`Try ${GRADE_LABEL[g]}`}
              title="Play the mark and sound"
              ><Icon name="play" size={14} /></button
            >
          </div>
        {/each}
      </div>
      <p class="faint small colors">
        Colors follow the theme unless you pick one.
        {#if ownColors}
          <button
            class="quiet"
            onclick={() =>
              save((x) => GRADES.forEach((g) => (x.cues[g].color = "auto")))}
            >Use theme colors</button
          >
        {/if}
      </p>
    </div>

    <div class="block">
      <h3>
        Thresholds <span class="faint small"
          >points lost on 19×19; smaller boards scale down</span
        >
      </h3>
      <div class="thresholds">
        {#each ["excellent", "good", "inaccuracy", "mistake"] as const as k (k)}
          <label>
            <span style:color={gradeColor(k, config.cues[k].color)}
              >{GRADE_LABEL[k]}</span
            >
            <span class="faint small">below</span>
            <input
              type="number"
              min="0.1"
              step="0.5"
              value={config.thresholds[k]}
              onchange={num((c, v) => (c.thresholds[k] = v))}
            />
          </label>
        {/each}
      </div>
    </div>
  </div>
</details>

<style>
  .sounds {
    align-self: flex-start;
    margin-left: -14px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .presets {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .preset {
    height: auto;
    padding: 10px 14px;
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 16px;
    text-align: left;
    white-space: normal;
    background: transparent;
  }
  .preset small {
    color: var(--text-3);
    font-weight: 400;
    font-size: var(--fs-sm);
    text-align: right;
  }
  .preset.on {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .custom {
    margin-top: 4px;
  }
  .advanced {
    display: flex;
    flex-direction: column;
    gap: 24px;
    padding-bottom: 8px;
  }
  .block h3 {
    margin-bottom: 8px;
  }
  .grades {
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow-x: auto;
  }
  .ghead,
  .grow {
    display: grid;
    grid-template-columns: 7.5rem 8rem 1fr 2.25rem;
    gap: 8px;
    align-items: center;
  }
  .grow.inactive {
    opacity: 0.5;
  }
  .grow :global(select) {
    width: 100%;
  }
  .gname {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 500;
  }
  .colors {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
  }
  .thresholds {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
    gap: 8px 16px;
  }
  .thresholds label {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .thresholds span:first-child {
    width: 6rem;
    font-weight: 500;
  }
  .thresholds input {
    width: 4.5rem;
  }
</style>
