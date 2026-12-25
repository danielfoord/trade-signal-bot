<script lang="ts">
  import type { Desk } from "../lib/desk.svelte";

  let { desk }: { desk: Desk } = $props();
</script>

<option value="">Built-in trend rule</option>
{#if desk.settings?.strategies.length}
  <optgroup label="Your strategies">
    {#each desk.settings.strategies as s (s.name)}<option value={s.name}>{s.name}</option>{/each}
  </optgroup>
{/if}
<optgroup label="Ready-made">
  {#each desk.readyMade as p (p.name)}<option value={p.name}>{p.name}</option>{/each}
</optgroup>
