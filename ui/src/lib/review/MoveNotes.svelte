<script lang="ts">
  // What people think about the position: judgement, comment and name.
  import { onDestroy } from "svelte";
  import type { Change, MoveNote, NodeView, PositionNote } from "../types";

  type Props = {
    node: NodeView;
    /** Who else is writing this comment. */
    writer: string | null;
    onchange: (c: Change) => void;
    /** The user starts (a node) or stops writing the comment. */
    onwriting: (node: number | null) => void;
  };
  let { node, writer, onchange, onwriting }: Props = $props();

  const MOVES: { note: MoveNote; sign: string; title: string }[] = [
    { note: "veryGood", sign: "!!", title: "Very good move" },
    { note: "good", sign: "!", title: "Good move" },
    { note: "interesting", sign: "!?", title: "Interesting move" },
    { note: "doubtful", sign: "?!", title: "Doubtful move" },
    { note: "bad", sign: "?", title: "Bad move" },
    { note: "veryBad", sign: "??", title: "Very bad move" },
  ];

  /** Saves a comment after a pause, so that undo takes back a sentence. */
  const PAUSE_MS = 800;

  /**
   * The comment being written. It stays with its node when somebody else
   * moves on meanwhile.
   */
  let draft = $state<{ node: number; text: string } | null>(null);
  let sent = "";
  let timer: ReturnType<typeof setTimeout> | undefined;

  function focus() {
    draft = { node: node.id, text: node.comment ?? "" };
    sent = draft.text;
    onwriting(node.id);
  }
  function send() {
    clearTimeout(timer);
    if (!draft || draft.text === sent) return;
    sent = draft.text;
    onchange({ type: "comment", node: draft.node, text: draft.text });
  }
  function write(e: Event) {
    const text = (e.currentTarget as HTMLTextAreaElement).value;
    if (!draft) focus();
    draft!.text = text;
    clearTimeout(timer);
    timer = setTimeout(send, PAUSE_MS);
  }
  function blur() {
    if (!draft) return;
    send();
    draft = null;
    onwriting(null);
  }
  onDestroy(blur);

  let away = $derived(!!draft && draft.node !== node.id);
</script>

<section class="part">
  <div class="part-head"><h3>This move</h3></div>
  <div class="signs" role="group" aria-label="Judgement">
    {#each MOVES as m (m.note)}
      {@const on = node.moveNote === m.note}
      <button
        class="pick"
        aria-pressed={on}
        aria-label={m.title}
        title={node.color ? m.title : "There is no move to judge here"}
        disabled={!node.color}
        onclick={() =>
          onchange({
            type: "moveNote",
            node: node.id,
            note: on ? null : m.note,
          })}>{m.sign}</button
      >
    {/each}
    <button
      class="pick"
      aria-pressed={node.hotspot}
      aria-label="Key position"
      title="Key position"
      onclick={() =>
        onchange({ type: "hotspot", node: node.id, on: !node.hotspot })}
      >★</button
    >
  </div>
  <textarea
    aria-label="Comment"
    placeholder="Comment"
    value={draft ? draft.text : (node.comment ?? "")}
    onfocus={focus}
    oninput={write}
    onblur={blur}
    disabled={!!writer}
  ></textarea>
  {#if writer}
    <p class="faint small">{writer} is writing this comment.</p>
  {:else if away}
    <p class="faint small">You are still writing about the earlier position.</p>
  {/if}
  <div class="pair">
    <input
      type="text"
      aria-label="Name of this position"
      placeholder="Name"
      value={node.name ?? ""}
      onchange={(e) =>
        onchange({ type: "name", node: node.id, text: e.currentTarget.value })}
    />
    <select
      aria-label="Who is better"
      value={node.positionNote ?? ""}
      onchange={(e) =>
        onchange({
          type: "positionNote",
          node: node.id,
          note: (e.currentTarget.value || null) as PositionNote | null,
        })}
    >
      <option value="">Who is better?</option>
      <option value="even">Even</option>
      <option value="black">Good for Black</option>
      <option value="white">Good for White</option>
      <option value="unclear">Unclear</option>
    </select>
  </div>
</section>

<style>
  .signs {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
  }
  .signs button {
    height: 30px;
    padding: 0;
  }
  textarea {
    font: inherit;
    width: 100%;
    height: 76px;
    min-height: 52px;
    padding: 8px 10px;
    resize: vertical;
    color: var(--text);
    background: var(--sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
  textarea:disabled {
    opacity: 0.6;
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .pair > * {
    min-width: 0;
    height: 32px;
    font-size: var(--fs-sm);
  }
</style>
