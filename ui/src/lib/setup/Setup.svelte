<script lang="ts">
  // First-start wizard: cannot be dismissed until KataGo can run.
  import type { EngineInfo, SetupInfo } from "../types";
  import EnginePanel from "./EnginePanel.svelte";

  type Props = {
    info: SetupInfo;
    engine: EngineInfo | null;
    ondone: () => void;
  };
  let { info, engine, ondone }: Props = $props();
</script>

<div class="backdrop" role="presentation">
  <div class="dialog" role="dialog" aria-label="Set up KataGo">
    <header><h2>Set up KataGo</h2></header>
    <div class="body">
      <p class="muted">
        Kiai plays and rates your moves with KataGo, a strong open-source Go AI.
        It runs entirely on this computer.
      </p>
      <EnginePanel {info} {engine} {ondone} />
    </div>
  </div>
</div>

<style>
  .dialog {
    width: min(560px, 100%);
  }
  .body {
    padding: 0 24px 24px;
    display: flex;
    flex-direction: column;
    gap: 24px;
    overflow: auto;
  }
</style>
