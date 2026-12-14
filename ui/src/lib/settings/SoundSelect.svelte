<script lang="ts">
  // Picks a sound: none, a built-in recording (grouped), or a user file.
  // ▶ plays it at `volume`.
  import { playCue } from "../feedback/sounds";
  import { isUserFile, resolveSound, soundGroups } from "./soundList";

  type Props = {
    value: string;
    sounds: string[];
    aliases: Record<string, string>;
    volume: number;
    onchange: (v: string) => void;
    /** Opens a file dialog; `null` hides the file option. */
    onpickfile?: (() => Promise<string | null>) | null;
  };
  let {
    value,
    sounds,
    aliases,
    volume,
    onchange,
    onpickfile = null,
  }: Props = $props();

  let groups = $derived(soundGroups(sounds, aliases));
  let file = $derived(isUserFile(value, sounds));

  async function change(v: string) {
    if (v !== "__file") return onchange(v);
    const path = await onpickfile?.();
    if (path) onchange(path);
  }

  function play() {
    if (value === "none") return;
    playCue({
      sound: file ? value : resolveSound(value, aliases),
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
    <option value="none">none</option>
    {#each groups as g (g.label)}
      <optgroup label={g.label}>
        {#each g.names as s (s)}
          <option value={s}>{s in aliases ? `${s} (${aliases[s]})` : s}</option>
        {/each}
      </optgroup>
    {/each}
    {#if onpickfile}
      <option value="__file"
        >{file ? value.split(/[\\/]/).pop() : "file…"}</option
      >
    {/if}
  </select>
  <button
    type="button"
    onclick={play}
    disabled={value === "none"}
    title="Listen"
    aria-label="Listen">▶</button
  >
</span>

<style>
  .pick {
    display: inline-flex;
    gap: 0.2rem;
    align-items: center;
  }
  select {
    max-width: 13rem;
  }
  button {
    padding: 0 0.4rem;
  }
</style>
