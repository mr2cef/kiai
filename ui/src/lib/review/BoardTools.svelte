<script lang="ts">
  // What a click on the board does. All tools are visible at once.
  import Icon from "../ui/Icon.svelte";
  import type { Color, Point, Transform } from "../types";
  import { hint, TOOLS, type Tool } from "./tools";

  type Props = {
    tool: Tool;
    text: string;
    from: Point | null;
    canUndo: boolean;
    canRedo: boolean;
    /** There are signs in this position. */
    drawn: boolean;
    toMove: Color;
    ontomove: () => void;
    /** Why the board cannot be turned; null if it can. */
    fixed: string | null;
    onturn: (how: Transform) => void;
    ontool: (t: Tool) => void;
    onundo: () => void;
    onredo: () => void;
    onclear: () => void;
  };
  let {
    tool,
    text = $bindable(),
    from,
    canUndo,
    canRedo,
    drawn,
    toMove,
    ontomove,
    fixed,
    onturn,
    ontool,
    onundo,
    onredo,
    onclear,
  }: Props = $props();

  const TURNS: [Transform, string][] = [
    ["turnRight", "Turn right"],
    ["turnLeft", "Turn left"],
    ["mirrorSides", "Mirror left and right"],
    ["mirrorTop", "Mirror top and bottom"],
    ["swapColors", "Swap colours"],
  ];
</script>

<section class="part">
  <div class="part-head">
    <h3>Board</h3>
    {#if drawn}
      <button
        class="quiet mini"
        onclick={onclear}
        title="Remove all signs in this position">Clear signs</button
      >
    {/if}
    <button
      class="icon mini"
      onclick={onundo}
      disabled={!canUndo}
      aria-label="Undo"
      title="Undo your last change (Ctrl Z)"><Icon name="undo" /></button
    >
    <button
      class="icon mini"
      onclick={onredo}
      disabled={!canRedo}
      aria-label="Redo"
      title="Redo (Ctrl Shift Z)"><Icon name="redo" /></button
    >
  </div>
  <div class="tools" role="group" aria-label="What a click on the board does">
    {#each TOOLS as t (t.id)}
      <button
        class="pick"
        aria-pressed={tool === t.id}
        aria-label={t.title}
        title={t.title}
        onclick={() => ontool(t.id)}
      >
        {#if t.icon}<Icon name={t.icon} size={20} />
        {:else if t.stone}<span class="stone {t.stone}"></span>
        {:else}{t.text}{/if}
      </button>
    {/each}
  </div>
  <div class="help">
    {#if tool === "text"}
      <input
        type="text"
        aria-label="Text to place"
        placeholder="Your text"
        maxlength="20"
        bind:value={text}
      />
    {/if}
    <span class="faint small">{hint(tool, from)}</span>
  </div>
  <div class="whole">
    <button
      class="mini"
      onclick={ontomove}
      title="Let {toMove === 'black' ? 'White' : 'Black'} play here instead"
      ><span class="stone small {toMove}"></span>
      {toMove === "black" ? "Black" : "White"} to play</button
    >
    <!-- A menu: it always shows its title. -->
    <select
      aria-label="Turn or mirror the whole record"
      title={fixed ?? "Turn or mirror the whole record"}
      disabled={!!fixed}
      value=""
      onchange={(e) => {
        const how = e.currentTarget.value as Transform;
        e.currentTarget.value = "";
        onturn(how);
      }}
    >
      <option value="" disabled hidden>Turn board</option>
      {#each TURNS as [id, words] (id)}<option value={id}>{words}</option
        >{/each}
    </select>
  </div>
</section>

<style>
  .tools {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 6px;
  }
  .tools button {
    padding: 0;
  }
  .stone {
    width: 17px;
    height: 17px;
    border-radius: 50%;
  }
  .stone.black {
    background: #121212;
    box-shadow: 0 0 0 1px rgb(255 255 255 / 0.35);
  }
  .stone.white {
    background: #f2f0ea;
    box-shadow: 0 0 0 1px rgb(0 0 0 / 0.35);
  }
  .stone.small {
    width: 13px;
    height: 13px;
    margin-right: 7px;
  }
  .whole {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .whole select {
    height: 30px;
    font-size: var(--fs-sm);
  }
  .help {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
  }
  .help input {
    width: 110px;
    height: 28px;
    font-size: var(--fs-sm);
  }
</style>
