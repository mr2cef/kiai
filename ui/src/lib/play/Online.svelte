<script lang="ts">
  // Play a friend over the internet: make an invitation code, or join with
  // one. The game starts as a `state` event with `online` set; the page then
  // closes this dialog.
  import { api } from "../api";
  import type { Color, OfferInfo } from "../types";
  import Icon from "../ui/Icon.svelte";

  type Props = {
    sizes: number[];
    /** KataGo visits for the live feedback. */
    visits: number;
    komi: number;
    onerror: (e: unknown) => void;
    onclose: () => void;
  };
  let { sizes, visits, komi, onerror, onclose }: Props = $props();

  let tab = $state<"invite" | "join">("invite");

  // Invite
  let size = $state(19);
  let color = $state<Color>("black");
  let feedback = $state(true);
  let code = $state<string | null>(null);
  let creating = $state(false);
  let copied = $state(false);

  // Join
  let pasted = $state("");
  let connecting = $state(false);
  let offer = $state<OfferInfo | null>(null);
  let accepting = $state(false);

  async function createCode() {
    creating = true;
    try {
      code = await api.onlineInvite({
        size,
        komi,
        handicap: 0,
        color,
        feedback,
        visits,
      });
    } catch (e) {
      onerror(e);
    } finally {
      creating = false;
    }
  }

  async function copy() {
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch (e) {
      onerror(e);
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
      await api.onlineAccept(visits);
      onclose();
    } catch (e) {
      onerror(e);
      offer = null;
    } finally {
      accepting = false;
    }
  }

  function close() {
    // Stops waiting for the friend, or declines their offer.
    if (code || offer) api.onlineCancel().catch(onerror);
    onclose();
  }

  function switchTab(t: "invite" | "join") {
    if (t === tab) return;
    if (code || offer) api.onlineCancel().catch(onerror);
    code = null;
    offer = null;
    tab = t;
  }

  const colorName = (c: Color) => (c === "black" ? "Black" : "White");
</script>

<div
  class="backdrop"
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && close()}
>
  <div class="dialog online" role="dialog" aria-label="Play a friend online">
    <header>
      <h2>Play a friend online</h2>
      <button class="icon" onclick={close} aria-label="Close"
        ><Icon name="close" size={18} /></button
      >
    </header>

    <div class="body">
      <div class="segmented" role="group" aria-label="Invite or join">
        <button
          aria-pressed={tab === "invite"}
          onclick={() => switchTab("invite")}>Invite</button
        >
        <button aria-pressed={tab === "join"} onclick={() => switchTab("join")}
          >Join with a code</button
        >
      </div>

      {#if tab === "invite"}
        {#if !code}
          <div class="field">
            <span class="label">Board</span>
            <div class="segmented" role="group" aria-label="Board size">
              {#each sizes as s (s)}
                <button aria-pressed={size === s} onclick={() => (size = s)}
                  >{s}×{s}</button
                >
              {/each}
            </div>
          </div>
          <div class="field">
            <span class="label">You play</span>
            <div class="segmented" role="group" aria-label="Your colour">
              {#each ["black", "white"] as const as c (c)}
                <button aria-pressed={color === c} onclick={() => (color = c)}
                  ><span class="stone {c}"></span>{colorName(c)}</button
                >
              {/each}
            </div>
          </div>
          <label class="setting">
            <span
              >Live feedback <small
                >Both of you hear and see how good your own moves are</small
              ></span
            >
            <input type="checkbox" bind:checked={feedback} />
          </label>
          <button class="primary big" onclick={createCode} disabled={creating}
            >{creating ? "Creating code…" : "Create invitation code"}</button
          >
        {:else}
          <p class="muted">
            Send this code to your friend. They open Kiai, choose ☰ → Play a
            friend online → Join with a code, and paste it.
          </p>
          <textarea class="code" readonly rows="5" value={code}></textarea>
          <button class="primary" onclick={copy}
            >{copied ? "Copied" : "Copy code"}</button
          >
          <p class="waiting muted small">
            <span class="dot"></span> Waiting for your friend… The code works once,
            while this window is open.
          </p>
        {/if}
      {:else if !offer}
        <p class="muted">Paste the code your friend sent you.</p>
        <textarea
          class="code"
          rows="4"
          placeholder="kiai…"
          bind:value={pasted}
          spellcheck="false"
        ></textarea>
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
            You play <span class="stone {offer.you}"></span>
            {colorName(offer.you)}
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
          <button class="quiet" onclick={close}>Decline</button>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .online {
    width: min(440px, 92vw);
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 4px 24px 24px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .label {
    font-size: var(--fs-sm);
    font-weight: 500;
    color: var(--text-2);
  }
  .segmented {
    display: flex;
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
  .stone {
    display: inline-block;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    vertical-align: -1px;
  }
  .stone.black {
    background: #111;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.25);
  }
  .stone.white {
    background: #f2f0ea;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.25);
  }
</style>
