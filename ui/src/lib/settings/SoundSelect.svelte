<script lang="ts">
  // Picks a sound: none, a built-in sound (Kiai's own set first, then the
  // other recordings by family), or a user file. ▶ plays it at `volume`.
  import { playCue } from "../feedback/sounds";
  import Icon from "../ui/Icon.svelte";
  import {
    isUserFile,
    resolveSound,
    soundGroups,
    soundLabel,
  } from "./soundList";

  type Props = {
    value: string;
    sounds: string[];
    /** Kiai's own sounds, listed first. */
    kiaiSounds?: string[];
    /** The Kosmos set: twins of `kiaiSounds`, same order. */
    cosmosSounds?: string[];
    /** Listen plays Kiai sounds as their Kosmos twins. */
    cosmos?: boolean;
    aliases: Record<string, string>;
    volume: number;
    onchange: (v: string) => void;
    /** Opens a file dialog; `null` hides the file option. */
    onpickfile?: (() => Promise<string | null>) | null;
    /** Show the listen button. */
    listen?: boolean;
  };
  let {
    value,
    sounds,
    kiaiSounds = [],
    cosmosSounds = [],
    cosmos = false,
    aliases,
    volume,
    onchange,
    onpickfile = null,
    listen = true,
  }: Props = $props();

  let groups = $derived(soundGroups(sounds, aliases, kiaiSounds, cosmosSounds));
  let file = $derived(isUserFile(value, sounds));

  async function change(v: string) {
    if (v !== "__file") return onchange(v);
    const path = await onpickfile?.();
    if (path) onchange(path);
  }

  function play() {
    if (value === "none") return;
    playCue({
      sound: file
        ? value
        : resolveSound(
            value,
            aliases,
            cosmos ? { from: kiaiSounds, to: cosmosSounds } : null,
          ),
      pitch: 0,
      volume: Math.max(volume, 0.3),
      repeat: 1,
      visual: "none",
      color: "#000",
      badge: false,
    });
  }
</script>

<span class="pick">
  <select
    value={file ? "__file" : value}
    onchange={(e) => change(e.currentTarget.value)}
    aria-label="Sound"
  >
    <option value="none">None</option>
    {#each groups as g (g.label)}
      <optgroup label={g.label}>
        {#each g.names as s (s)}
          <option value={s}>{soundLabel(s, aliases)}</option>
        {/each}
      </optgroup>
    {/each}
    {#if onpickfile}
      <option value="__file"
        >{file ? value.split(/[\\/]/).pop() : "Own file…"}</option
      >
    {/if}
  </select>
  {#if listen}
    <button
      type="button"
      class="icon"
      onclick={play}
      disabled={value === "none"}
      title="Listen"
      aria-label="Listen"><Icon name="volume" size={15} /></button
    >
  {/if}
</span>

<style>
  .pick {
    display: inline-flex;
    gap: 0.15rem;
    align-items: center;
    min-width: 0;
    max-width: 100%;
  }
  select {
    min-width: 0;
    width: 13rem;
    max-width: 100%;
    flex: 1;
  }
</style>
