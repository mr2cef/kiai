<script lang="ts">
  // Review with friends: invite them, join them, and what the host decides.
  import { api } from "../api";
  import Dialog from "../ui/Dialog.svelte";
  import { prefs } from "../theme/prefs.svelte";
  import type { ReviewState } from "../types";
  import { doing } from "./together";

  type Props = {
    review: ReviewState | null;
    onupdate: (r: ReviewState) => void;
    /** A friend's review is on the screen now. */
    onjoined: (r: ReviewState) => void;
    onerror: (e: unknown) => void;
    onclose: () => void;
  };
  let { review, onupdate, onjoined, onerror, onclose }: Props = $props();

  let shared = $derived(review?.shared?.connected ? review.shared : null);
  let tab = $state<"invite" | "join">(
    // svelte-ignore state_referenced_locally
    review && review.source !== "shared" ? "invite" : "join",
  );
  let code = $state("");
  let busy = $state(false);
  let copied = $state(false);

  async function run(f: () => Promise<void>) {
    busy = true;
    try {
      await f();
    } catch (e) {
      onerror(e);
    } finally {
      busy = false;
    }
  }

  const invite = () =>
    run(async () => {
      await api.reviewShare(prefs.name.trim());
    });
  const join = () =>
    run(async () => onjoined(await api.reviewJoin(code, prefs.name.trim())));
  const leave = () =>
    run(async () => {
      onupdate(await api.reviewLeave());
      onclose();
    });
  const showAnalysis = (on: boolean) =>
    run(async () => onupdate(await api.reviewShowAnalysis(on)));
  const copy = () =>
    run(async () => {
      if (!shared?.code) return;
      await navigator.clipboard.writeText(shared.code);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    });
</script>

<Dialog title="Review together" width={440} {onclose}>
  {#if shared}
    {#if shared.code}
      <p class="muted">
        Send this code to your friends. They open Kiai, choose Review →
        Together… → Join, and paste it. It works for up to seven friends, and
        again after a lost connection.
      </p>
      <textarea class="code" readonly rows="5" value={shared.code}></textarea>
      <button class="primary" onclick={copy}
        >{copied ? "Copied" : "Copy code"}</button
      >
    {/if}
    <div>
      {#each shared.people as p (p.id)}
        <div class="setting">
          <span>{p.name}{p.id === shared.me ? " (you)" : ""}</span>
          <span class="faint small">{doing(shared, p.id)}</span>
        </div>
      {/each}
    </div>
    {#if shared.host}
      <label class="setting">
        <span
          >KataGo's opinion <small
            >Off: think for yourselves first. Applies to everybody.</small
          ></span
        >
        <input
          type="checkbox"
          checked={shared.showAnalysis}
          disabled={busy}
          onchange={(e) => showAnalysis(e.currentTarget.checked)}
        />
      </label>
    {/if}
    <button class="danger" onclick={leave} disabled={busy}
      >{shared.host ? "End for everybody" : "Leave"}</button
    >
    <p class="faint small">Everybody keeps the whole review and can save it.</p>
  {:else}
    <div class="segmented" role="group" aria-label="Invite or join">
      <button aria-pressed={tab === "invite"} onclick={() => (tab = "invite")}
        >Invite</button
      >
      <button aria-pressed={tab === "join"} onclick={() => (tab = "join")}
        >Join</button
      >
    </div>
    <label class="field">
      <span class="faint small">Your name, as your friends see it</span>
      <input type="text" maxlength="30" bind:value={prefs.name} />
    </label>
    {#if tab === "invite"}
      <p class="muted">
        Everybody sees the same position and can move, draw and write.
      </p>
      {#if !review}
        <p class="faint small">Open a game first, or start an empty board.</p>
      {:else if review.sharing}
        <p class="faint small">This ends the review you are sharing now.</p>
      {/if}
      <button class="primary" onclick={invite} disabled={busy || !review}
        >{busy ? "Creating code…" : "Create invitation code"}</button
      >
    {:else}
      <textarea
        class="code"
        rows="5"
        placeholder="kiaireview…"
        aria-label="Invitation code"
        spellcheck="false"
        bind:value={code}
      ></textarea>
      {#if review?.unsaved.shared}
        <p class="faint small">
          This replaces your copy of the last shared review. Save it first if
          you want to keep it.
        </p>
      {/if}
      <button class="primary" onclick={join} disabled={busy || !code.trim()}
        >{busy ? "Connecting…" : "Join"}</button
      >
    {/if}
  {/if}
</Dialog>

<style>
  .segmented {
    display: flex;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .code {
    width: 100%;
    font-family: ui-monospace, monospace;
    font-size: var(--fs-sm);
    word-break: break-all;
    resize: none;
    padding: 10px 12px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: var(--sunken);
    color: var(--text);
  }
</style>
