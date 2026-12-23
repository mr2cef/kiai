<script lang="ts">
  import type { Color } from "../types";
  let { color }: { color: Color } = $props();
</script>

<span class={color}></span>

<style>
  span {
    display: inline-block;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    vertical-align: -1px;
  }
  .black {
    background: #111;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.25);
  }
  .white {
    background: #f2f0ea;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.25);
  }
</style>
