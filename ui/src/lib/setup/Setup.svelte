<script lang="ts">
  // First-start wizard: cannot be dismissed until KataGo can run.
  import type { EngineInfo, SetupInfo } from "../types";
  import Dialog from "../ui/Dialog.svelte";
  import EnginePanel from "./EnginePanel.svelte";

  type Props = {
    info: SetupInfo;
    engine: EngineInfo | null;
    ondone: () => void;
  };
  let { info, engine, ondone }: Props = $props();
</script>

<Dialog title="Set up KataGo" width={560}>
  <p class="muted">
    Kiai plays and rates your moves with KataGo, a strong open-source Go AI. It
    runs entirely on this computer.
  </p>
  <EnginePanel {info} {engine} {ondone} />
</Dialog>
