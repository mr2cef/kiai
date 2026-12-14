<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { formatBoardSizes } from "$lib/format";

  type AppInfo = { name: string; version: string; board_sizes: number[] };

  let info = $state<AppInfo | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    invoke<AppInfo>("app_info")
      .then((i) => (info = i))
      .catch((e) => (error = String(e)));
  });
</script>

<main>
  <h1>気合 Kiai</h1>
  <p class="tagline">Feel every move.</p>
  {#if info}
    <p>v{info.version} · boards: {formatBoardSizes(info.board_sizes)}</p>
  {:else if error}
    <p class="error">Backend not reachable: {error}</p>
  {:else}
    <p>Loading…</p>
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
    background: #1e1b18;
    color: #f3ead8;
  }
  main {
    min-height: 100vh;
    display: grid;
    place-content: center;
    text-align: center;
  }
  h1 {
    font-size: 3rem;
    margin: 0;
  }
  .tagline {
    color: #d9a441;
  }
  .error {
    color: #e74c3c;
  }
</style>
