<script module lang="ts">
  export type Tab = "feedback" | "sound" | "appearance" | "engine" | "help";
</script>

<script lang="ts">
  // The one settings dialog: Feedback · Sound · Appearance · Engine · Help.
  // Every change is saved at once; there is no Save button.
  import { api } from "../api";
  import { prefs } from "../theme/prefs.svelte";
  import Dialog from "../ui/Dialog.svelte";
  import Icon from "../ui/Icon.svelte";
  import ShortcutList from "../ui/ShortcutList.svelte";
  import { isHelpKey, isTyping } from "../ui/shortcuts";
  import EnginePanel from "../setup/EnginePanel.svelte";
  import FeedbackTab from "./FeedbackTab.svelte";
  import SoundTab from "./SoundTab.svelte";
  import Diagnostics from "./Diagnostics.svelte";
  import AppearanceTab from "./AppearanceTab.svelte";
  import type {
    AppInfo,
    EngineInfo,
    FeedbackConfig,
    Preset,
    SetupInfo,
  } from "../types";

  type Props = {
    config: FeedbackConfig;
    info: AppInfo;
    engine: EngineInfo | null;
    tab?: Tab;
    onsaved: (c: FeedbackConfig) => void;
    onerror: (e: unknown) => void;
    onclose: () => void;
    onpickfile: () => Promise<string | null>;
    /** The engine settings were applied (KataGo restarts). */
    onengine: () => void;
  };
  let {
    config,
    info,
    engine,
    tab = $bindable("feedback"),
    onsaved,
    onerror,
    onclose,
    onpickfile,
    onengine,
  }: Props = $props();

  const TABS: { id: Tab; label: string }[] = [
    { id: "feedback", label: "Feedback" },
    { id: "sound", label: "Sound" },
    { id: "appearance", label: "Appearance" },
    { id: "engine", label: "Engine" },
    { id: "help", label: "Help" },
  ];

  const DEPTHS = [
    { visits: 50, label: "Fast" },
    { visits: 200, label: "Normal" },
    { visits: 800, label: "Deep" },
  ];

  // Changes are saved one after another, each on top of the last result.
  let queue: Promise<void> = Promise.resolve();

  /** Saves a change. Taste (sound set, volume) keeps the preset. */
  function save(change: (c: FeedbackConfig) => void, custom = true) {
    queue = queue.then(async () => {
      const next = structuredClone($state.snapshot(config));
      change(next);
      if (custom) next.preset = "custom";
      try {
        onsaved(await api.saveFeedbackConfig(next));
      } catch (e) {
        onerror(e);
      }
    });
  }

  function choosePreset(p: Preset) {
    queue = queue.then(async () => {
      try {
        onsaved(await api.setFeedbackPreset(p));
      } catch (e) {
        onerror(e);
      }
    });
  }

  let setup = $state<SetupInfo | null>(null);
  const loadSetup = () => api.setupInfo().then((s) => (setup = s), onerror);
  $effect(() => {
    if (tab === "engine") loadSetup();
  });

  /** KataGo restarts: what was chosen is now in use. */
  function engineApplied() {
    loadSetup();
    onengine();
  }

  /** `?` shows the shortcuts, and hides them again. */
  function onkey(e: KeyboardEvent) {
    if (!isHelpKey(e) || isTyping(e)) return;
    e.preventDefault();
    if (tab === "help") onclose();
    else tab = "help";
  }
</script>

<svelte:window onkeydown={onkey} />

<Dialog title="Settings" width={960} bare {onclose}>
  <nav aria-label="Settings sections">
    <h2>Settings</h2>
    {#each TABS as t (t.id)}
      <button
        class="tab"
        aria-current={tab === t.id ? "page" : undefined}
        onclick={() => (tab = t.id)}>{t.label}</button
      >
    {/each}
    <span class="faint small version">Kiai {info.version}</span>
  </nav>

  <div class="content">
    <header>
      <h2>{TABS.find((t) => t.id === tab)?.label}</h2>
      <button
        class="icon"
        onclick={onclose}
        aria-label="Close"
        title="Close (Esc)"><Icon name="close" size={18} /></button
      >
    </header>
    <div class="body">
      {#if tab === "feedback"}
        <FeedbackTab
          {config}
          {info}
          {save}
          onpreset={choosePreset}
          {onerror}
          onsounds={() => (tab = "sound")}
        />
      {:else if tab === "sound"}
        <SoundTab {config} {info} {save} {onpickfile} {onerror} />
      {:else if tab === "appearance"}
        <AppearanceTab />
      {:else if tab === "help"}
        <Diagnostics {engine} />
        <ShortcutList />
      {:else}
        <section>
          <div class="setting">
            <span
              >Analysis depth <small
                >Deeper is more exact and slower. Used in games and reviews.</small
              ></span
            >
            <div class="segmented" role="group" aria-label="Analysis depth">
              {#each DEPTHS as d (d.visits)}
                <button
                  aria-pressed={prefs.visits === d.visits}
                  title={`${d.visits} visits per position`}
                  onclick={() => (prefs.visits = d.visits)}>{d.label}</button
                >
              {/each}
            </div>
          </div>
        </section>
        {#if setup}
          <EnginePanel info={setup} {engine} ondone={engineApplied} />
        {/if}
      {/if}
    </div>
  </div>
</Dialog>

<style>
  nav {
    width: 190px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 20px 12px;
    background: var(--bg);
    border-right: 1px solid var(--line);
  }
  nav h2 {
    padding: 0 10px 12px;
  }
  .tab {
    justify-content: flex-start;
    background: transparent;
    border-color: transparent;
    color: var(--text-2);
  }
  .tab:hover:not(:disabled) {
    background: var(--raised);
    border-color: transparent;
    color: var(--text);
  }
  .tab[aria-current="page"] {
    background: var(--raised);
    color: var(--text);
  }
  .version {
    margin-top: auto;
    padding: 0 10px;
  }
  .content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .content header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 16px 8px 28px;
  }
  .body {
    flex: 1;
    overflow: auto;
    padding: 4px 28px 28px;
    display: flex;
    flex-direction: column;
    gap: 28px;
  }
</style>
