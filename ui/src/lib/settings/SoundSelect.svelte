<script lang="ts">
  // Picks a sound: none, a role of the sound set, a library sound (by
  // group), or a user file. ▶ plays it at `volume`.
  import { playCue } from "../feedback/sounds";
  import Icon from "../ui/Icon.svelte";
  import {
    isUserFile,
    resolveSound,
    soundGroups,
    soundLabel,
    type SetSounds,
  } from "./soundList";

  type Props = {
    value: string;
    sounds: string[];
    /** Roles of the sound set, listed first. */
    roles?: string[];
    /** The active set's sounds: listen plays a role as the set's sound. */
    setSounds?: SetSounds | null;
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
    roles = [],
    setSounds = null,
    aliases,
    volume,
    onchange,
    onpickfile = null,
    listen = true,
  }: Props = $props();

  let groups = $derived(soundGroups(sounds, aliases, roles));
  let file = $derived(isUserFile(value, sounds));

  async function change(v: string) {
    if (v !== "__file") return onchange(v);
    const path = await onpickfile?.();
    if (path) onchange(path);
  }

  let playable = $derived(
    file
      ? value
      : value === "none"
        ? null
        : resolveSound(value, aliases, setSounds),
  );

  function play() {
    if (!playable) return;
    playCue({
      sound: playable,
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
      disabled={!playable}
      title={playable ? "Listen" : "Silent in this sound set"}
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
