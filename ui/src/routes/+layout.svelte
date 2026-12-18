<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { applyTheme } from "$lib/theme/prefs.svelte";
  let { children } = $props();
  onMount(applyTheme);
</script>

{@render children()}
