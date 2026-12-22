<script lang="ts">
  // The top of the side panel, the same in both places: Play | Review,
  // mute and settings (docs/UI_STRUCTURE.md).
  import Icon from "./Icon.svelte";

  export type Place = "play" | "review";
  type Props = {
    place: Place;
    muted: boolean;
    /** The feedback config is loaded. */
    canMute: boolean;
    onplace: (p: Place) => void;
    onmute: () => void;
    onsettings: () => void;
  };
  let { place, muted, canMute, onplace, onmute, onsettings }: Props = $props();

  const PLACES: { id: Place; label: string; title: string }[] = [
    { id: "play", label: "Play", title: "Play (Ctrl 1)" },
    { id: "review", label: "Review", title: "Review (Ctrl 2)" },
  ];
  let tabs: HTMLElement;

  /** Arrow keys switch, as in every tab list. */
  function onkey(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    e.stopPropagation();
    const other = place === "play" ? 1 : 0;
    onplace(PLACES[other].id);
    // The bar may be drawn anew by the other place.
    requestAnimationFrame(() =>
      tabs?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus(),
    );
  }
</script>

<header>
  <div
    class="segmented"
    role="tablist"
    aria-label="Place"
    tabindex="-1"
    bind:this={tabs}
    onkeydown={onkey}
  >
    {#each PLACES as p (p.id)}
      <button
        role="tab"
        aria-selected={place === p.id}
        tabindex={place === p.id ? 0 : -1}
        title={p.title}
        onclick={() => onplace(p.id)}>{p.label}</button
      >
    {/each}
  </div>
  <button
    class="icon"
    onclick={onmute}
    disabled={!canMute}
    aria-pressed={muted}
    aria-label={muted ? "Sound off" : "Sound on"}
    title={muted ? "Sound off" : "Sound on"}
    ><Icon name={muted ? "mute" : "volume"} size={18} /></button
  >
  <button
    class="icon"
    onclick={onsettings}
    aria-label="Settings"
    title="Settings (Ctrl ,)"><Icon name="gear" size={18} /></button
  >
</header>

<style>
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: -8px;
  }
  .segmented {
    flex: 1;
    margin-right: 8px;
  }
</style>
