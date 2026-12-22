<script lang="ts">
  // Every keyboard shortcut (Settings → Help, also with the `?` key).
  import { SHORTCUTS } from "./shortcuts";
</script>

{#each SHORTCUTS as g (g.title)}
  <section>
    <h3>{g.title}</h3>
    <dl>
      {#each g.items as s (s.label)}
        <dt>
          {#each s.keys as k, i (i)}<kbd>{k}</kbd>{/each}
        </dt>
        <dd>{s.label}</dd>
      {/each}
    </dl>
  </section>
{/each}
<p class="faint small">On macOS, ⌘ works wherever Ctrl is shown.</p>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  dl {
    display: grid;
    grid-template-columns: 8.5rem 1fr;
    gap: 6px 16px;
    margin: 0;
  }
  dt {
    display: flex;
    gap: 4px;
  }
  dd {
    margin: 0;
    color: var(--text-2);
  }
  kbd {
    font-family: inherit;
    font-size: var(--fs-xs);
    min-width: 22px;
    padding: 2px 6px;
    text-align: center;
    border: 1px solid var(--line-strong);
    border-bottom-width: 2px;
    border-radius: 4px;
    background: var(--sunken);
    color: var(--text-2);
  }
</style>
