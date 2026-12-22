<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { applyTheme } from "$lib/theme/prefs.svelte";
  import { limitContextMenu } from "$lib/ui/contextmenu";
  let { children } = $props();
  onMount(() => {
    const undo = [applyTheme(), limitContextMenu()];
    return () => undo.forEach((f) => f());
  });
</script>

{@render children()}
