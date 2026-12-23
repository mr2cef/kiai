<script lang="ts">
  // How far the running download is, and the way to stop it.
  import { download } from "./download.svelte";
  import { formatMb, percent } from "./progress";
</script>

<span class="progress">
  <progress value={download.received} max={download.total ?? undefined}
  ></progress>
  <small class="num"
    >{download.total
      ? `${percent(download.received, download.total)} %`
      : formatMb(download.received)}</small
  >
</span>
<button class="quiet" onclick={download.cancel}>Cancel</button>

<style>
  .progress {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
  }
  progress {
    width: 96px;
  }
  small {
    color: var(--text-3);
    font-size: var(--fs-sm);
  }
</style>
