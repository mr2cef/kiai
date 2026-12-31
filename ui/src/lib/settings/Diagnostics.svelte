<script lang="ts">
  // "Something does not work" (Settings → Help): a test sound, and the state
  // of sound and KataGo to copy into a bug report (issue #47).
  import { api } from "../api";
  import type { Diagnostics, EngineInfo } from "../types";

  let { engine }: { engine: EngineInfo | null } = $props();

  let report = $state<Diagnostics | null>(null);
  let sound = $state<string | null>(null);
  let failed = $state<string | null>(null);
  let copied = $state(false);
  let testing = $state(false);

  const load = () =>
    api.diagnostics().then(
      (r) => (report = r),
      (e) => (failed = String(e)),
    );
  // Also when KataGo's status changes while this is open.
  $effect(() => {
    void engine;
    load();
  });

  async function test() {
    testing = true;
    try {
      await api.testSound();
      sound =
        "Playing. If you hear nothing, check the volume and the output device of your computer.";
    } catch (e) {
      sound = String(e);
    }
    testing = false;
    load();
  }

  async function copy() {
    failed = null;
    try {
      report = await api.diagnostics();
      await navigator.clipboard.writeText(report.text);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch (e) {
      failed = `Could not copy (${e}). Select the text below instead.`;
    }
  }
</script>

<section>
  <h3>Something does not work?</h3>
  <div class="row">
    <button onclick={test} disabled={testing}>Play a test sound</button>
    <button onclick={copy}>{copied ? "Copied" : "Copy for a bug report"}</button
    >
  </div>
  {#if sound}<p class="small" role="status">{sound}</p>{/if}
  {#if failed}<p class="small" role="alert">{failed}</p>{/if}
  {#if report}
    <details>
      <summary>What is copied</summary>
      <p class="faint small">
        Your user name, folders, network addresses and invitation codes are left
        out. The name of a sound device can contain a name.
      </p>
      {#each report.sections as s (s.title)}
        <h4>{s.title}</h4>
        <dl>
          {#each s.rows as [label, value], i (i)}
            {#if label}<dt>{label}</dt>{/if}
            <dd class:wide={!label}>{value}</dd>
          {/each}
        </dl>
      {/each}
    </details>
  {/if}
</section>

<style>
  section,
  details[open] {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  summary {
    cursor: pointer;
    color: var(--text-2);
  }
  h4 {
    margin: 6px 0 0;
    font-size: var(--fs-sm);
  }
  dl {
    display: grid;
    grid-template-columns: 8.5rem 1fr;
    gap: 4px 16px;
    margin: 0;
    font-size: var(--fs-sm);
    user-select: text;
  }
  dt {
    color: var(--text-3);
  }
  dd {
    margin: 0;
    color: var(--text-2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .wide {
    grid-column: 1 / -1;
  }
</style>
