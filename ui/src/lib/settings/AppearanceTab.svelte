<script lang="ts">
  // Settings → Appearance: light/dark, the generated colors, what the play
  // screen shows. Stored in this window only (prefs).
  import { GRADE_LABEL } from "../feedback/grades";
  import { DEFAULT_SEED, newSeed } from "../theme/palette";
  import { prefs, type Scheme } from "../theme/prefs.svelte";
  import { GRADES } from "../types";

  const SCHEMES: { id: Scheme; label: string }[] = [
    { id: "system", label: "System" },
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
  ];

  let t = $derived(prefs.palette.tokens);
  let swatches = $derived([
    t.bg,
    t.surface,
    t.raised,
    t["text-3"],
    t.text,
    t["accent-fill"],
  ]);
</script>

<section>
  <div class="setting">
    <span>Light or dark</span>
    <div class="segmented" role="group" aria-label="Light or dark">
      {#each SCHEMES as s (s.id)}
        <button
          aria-pressed={prefs.scheme === s.id}
          onclick={() => (prefs.scheme = s.id)}>{s.label}</button
        >
      {/each}
    </div>
  </div>
</section>

<section>
  <h3>Colors</h3>
  <p class="muted small">
    Kiai mixes its colors from a random number: a base hue tints the surfaces,
    one accent sits in harmony with it, and the grade colors keep their meaning.
    Shuffle until you like it.
  </p>
  <div class="preview">
    <div class="strip" aria-hidden="true">
      {#each swatches as c, i (i)}<span style:background={c}></span>{/each}
    </div>
    <div class="grades">
      {#each GRADES as g (g)}
        <span class="grade"
          ><i style:background={prefs.palette.grades[g]}></i>{GRADE_LABEL[
            g
          ]}</span
        >
      {/each}
    </div>
  </div>
  <div class="actions">
    <button onclick={() => (prefs.seed = newSeed())}>Shuffle colors</button>
    <button
      class="quiet"
      disabled={prefs.seed === DEFAULT_SEED}
      onclick={() => (prefs.seed = DEFAULT_SEED)}>Back to default</button
    >
    <span class="faint small num seed">No. {prefs.seed}</span>
  </div>
</section>

<section>
  <h3>While playing</h3>
  <label class="setting">
    <span>Show the win chance <small>A bar with KataGo's estimate</small></span>
    <input type="checkbox" bind:checked={prefs.showWinrate} />
  </label>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .preview {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    overflow: hidden;
  }
  .strip {
    display: flex;
    height: 40px;
  }
  .strip span {
    flex: 1;
  }
  .grades {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    padding: 10px 12px;
    background: var(--bg);
    font-size: var(--fs-sm);
  }
  .grade {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .grade i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .seed {
    margin-left: auto;
  }
</style>
