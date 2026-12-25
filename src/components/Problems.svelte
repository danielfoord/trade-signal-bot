<script lang="ts">
  import type { Desk } from "../lib/desk.svelte";

  let { desk }: { desk: Desk } = $props();
  const CREDITS = "https://platform.claude.com/buy_credits";
  const needsCredits = $derived(desk.problems.some((p) => p.includes("credit balance is too low")));
</script>

{#if desk.problems.length}
  <div class="problems" role="alert">
    <div class="text">
      {#if needsCredits}
        <p><strong>Your Claude account has no API credits.</strong> Reviews, chat and news need them. Everything else works without.</p>
      {:else}
        {#each desk.problems as problem, i (i)}<p>{problem}</p>{/each}
      {/if}
    </div>
    {#if needsCredits}<button class="primary" onclick={() => desk.openLink(CREDITS)}>Add credits</button>{/if}
    <button onclick={() => (desk.problems = [])}>Dismiss</button>
  </div>
{/if}

<style>
  .problems { flex: none; display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--raised); border-bottom: 1px solid var(--line); border-left: 3px solid var(--sell); }
  .text { flex: 1; min-width: 0; max-height: 90px; overflow: auto; overflow-wrap: anywhere; }
  p { margin: 0; }
</style>
