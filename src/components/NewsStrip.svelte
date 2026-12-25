<script lang="ts">
  import { clock, utc } from "../lib/format";
  import type { Agenda } from "../lib/types";

  // The next day as Forex Factory colours it. Solid blocks are times when nothing new is recommended.
  let { agenda, now = Date.now() }: { agenda: Agenda; now?: number } = $props();
  const SPAN = 24 * 3_600_000;
  const at = (time: string) => ((utc(time).getTime() - now) / SPAN) * 100;
  const ahead = $derived(agenda.windows.filter((w) => at(w.to) > 0 && at(w.from) < 100));
</script>

<div class="strip" role="list" aria-label="News in the next 24 hours">
  <span class="muted">Now</span>
  {#each ahead as w (w.from + w.event.currency + w.event.title)}
    <span
      role="listitem"
      class={["block", w.event.impact, { shown: !w.blocks }]}
      style:left="{Math.max(0, at(w.from))}%"
      style:width="{Math.max(0.6, Math.min(100, at(w.to)) - Math.max(0, at(w.from)))}%"
      title="{clock(w.event.time)} {w.event.currency} {w.event.title}{w.blocks ? ' · no new trades' : ''}"
      aria-label="{clock(w.event.time)} {w.event.currency} {w.event.title}"
    ></span>
  {/each}
  <span class="muted end">+24h</span>
</div>

<style>
  .strip { position: relative; display: flex; justify-content: space-between; align-items: center; height: 22px; flex: none; border: 1px solid var(--line); border-radius: 3px; padding: 0 6px; font-size: 10px; }
  .block { position: absolute; top: 2px; bottom: 2px; background: var(--holiday); opacity: 0.85; border-radius: 2px; }
  .block.high { background: var(--high); }
  .block.medium { background: var(--medium); }
  .block.low { background: var(--low); }
  .block.shown { top: 14px; }
</style>
