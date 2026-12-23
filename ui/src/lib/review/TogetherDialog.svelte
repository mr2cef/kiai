<script lang="ts">
  // Review with friends: invite them, join them, and what the host decides.
  import { api } from "../api";
  import Dialog from "../ui/Dialog.svelte";
  import InviteCode from "../ui/InviteCode.svelte";
  import { prefs } from "../theme/prefs.svelte";
  import type { ReviewState } from "../types";
  import { doing } from "./together";

  type Props = {
    review: ReviewState | null;
    /** A friend's review is on the screen now. */
    onjoined: () => void;
    onerror: (e: unknown) => void;
    onclose: () => void;
  };
  let { review, onjoined, onerror, onclose }: Props = $props();

  let shared = $derived(review?.shared?.connected ? review.shared : null);
  let tab = $state<"invite" | "join">(
    // svelte-ignore state_referenced_locally
    review && !review.shared ? "invite" : "join",
  );
  let code = $state("");
  let busy = $state(false);
  /** Joining replaces the record that is open: asks once more. */
  let asked = $state(false);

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
  const join = () => {
    if (review?.unsaved.file && !asked) {
      asked = true;
      return;
    }
    return run(async () => {
      await api.reviewJoin(code, prefs.name.trim());
      onjoined();
    });
  };
  const leave = () =>
    run(async () => {
      await api.reviewLeave();
      onclose();
    });
  const showAnalysis = (on: boolean) => run(() => api.reviewShowAnalysis(on));
</script>

<Dialog title="Review together" width={440} {onclose}>
  {#if shared}
    {#if shared.code}
      <p class="muted">
        Send this code to your friends. They open Kiai, choose Review →
        Together… → Join, and paste it. It works for up to seven friends, and
        again after a lost connection.
      </p>
      <InviteCode code={shared.code} readonly {onerror} />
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
      <InviteCode bind:code />
      {#if asked}
        <p class="small" role="alert">
          Your friend's review replaces the record you have open. Your changes
          to it are not saved and will be lost.
        </p>
      {/if}
      <button class="primary" onclick={join} disabled={busy || !code.trim()}
        >{busy ? "Connecting…" : asked ? "Join without saving" : "Join"}</button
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
</style>
