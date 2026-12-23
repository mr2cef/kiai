<script lang="ts">
  // Play a friend over the internet: make an invitation code, or join with
  // one. The game starts as a `state` event with `online` set; the page then
  // closes the dialog around this.
  import { api } from "../api";
  import type { Color, GameSetup } from "../types";
  import InviteCode from "../ui/InviteCode.svelte";
  import BoardChoice from "./BoardChoice.svelte";
  import StoneDot from "./StoneDot.svelte";

  type Props = {
    sizes: number[];
    komi: number;
    onerror: (e: unknown) => void;
  };
  let { sizes, komi, onerror }: Props = $props();

  let tab = $state<"invite" | "join">("invite");

  // Invite
  let size = $state(19);
  let color = $state<Color>("black");
  let feedback = $state(true);
  let code = $state<string | null>(null);
  let creating = $state(false);

  // Join
  let pasted = $state("");
  let connecting = $state(false);
  let offer = $state<GameSetup | null>(null);
  let accepting = $state(false);

  async function createCode() {
    creating = true;
    try {
      code = await api.onlineInvite({
        size,
        komi,
        handicap: 0,
        host: color,
        feedback,
      });
    } catch (e) {
      onerror(e);
    } finally {
      creating = false;
    }
  }

  async function connect() {
    connecting = true;
    try {
      offer = await api.onlineJoin(pasted.trim());
    } catch (e) {
      onerror(e);
    } finally {
      connecting = false;
    }
  }

  async function accept() {
    accepting = true;
    try {
      await api.onlineAccept();
    } catch (e) {
      onerror(e);
      offer = null;
    } finally {
      accepting = false;
    }
  }

  /** Stops waiting for the friend, or declines their offer. */
  export function cancel() {
    if (code || offer) api.onlineCancel().catch(onerror);
    code = null;
    offer = null;
  }

  function switchTab(t: "invite" | "join") {
    if (t === tab) return;
    cancel();
    tab = t;
  }

  /** The colour the host leaves for you. */
  let yours = $derived<Color>(offer?.host === "black" ? "white" : "black");
</script>

<div class="segmented" role="group" aria-label="Invite or join">
  <button aria-pressed={tab === "invite"} onclick={() => switchTab("invite")}
    >Invite</button
  >
  <button aria-pressed={tab === "join"} onclick={() => switchTab("join")}
    >Join with a code</button
  >
</div>

{#if tab === "invite"}
  {#if !code}
    <BoardChoice {sizes} bind:size bind:color />
    <label class="setting">
      <span
        >Live feedback <small
          >Both of you hear and see how good your own moves are. KataGo runs on
          your computer.</small
        ></span
      >
      <input type="checkbox" bind:checked={feedback} />
    </label>
    <button class="primary big" onclick={createCode} disabled={creating}
      >{creating ? "Creating code…" : "Create invitation code"}</button
    >
  {:else}
    <p class="muted">
      Send this code to your friend. They open Kiai, choose New game… → Friend
      online → Join with a code, and paste it.
    </p>
    <InviteCode {code} readonly {onerror} />
    <p class="waiting muted small">
      <span class="dot"></span> Waiting for your friend… The code works once, while
      this window is open.
    </p>
  {/if}
{:else if !offer}
  <p class="muted">Paste the code your friend sent you.</p>
  <InviteCode bind:code={pasted} />
  <button
    class="primary big"
    onclick={connect}
    disabled={connecting || !pasted.trim()}
    >{connecting ? "Connecting…" : "Connect"}</button
  >
{:else}
  <p>Your friend invites you to a game:</p>
  <ul class="offer">
    <li>{offer.size}×{offer.size}, komi {offer.komi}</li>
    <li>
      You play <StoneDot color={yours} />
      {yours === "black" ? "Black" : "White"}
    </li>
    <li>
      {offer.feedback
        ? "Live feedback for both of you"
        : "No live feedback; review the game afterwards"}
    </li>
  </ul>
  <div class="row">
    <button class="primary" onclick={accept} disabled={accepting}
      >{accepting ? "Starting…" : "Play"}</button
    >
    <button class="quiet" onclick={cancel}>Decline</button>
  </div>
{/if}

<style>
  .segmented {
    display: flex;
  }
  .big {
    height: 44px;
  }
  .waiting {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .dot {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: var(--accent);
    animation: pulse 1.4s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }
  .offer {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .row {
    display: flex;
    gap: 8px;
  }
</style>
