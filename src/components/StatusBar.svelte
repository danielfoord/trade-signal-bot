<script lang="ts">
  import type { Desk } from "../lib/desk.svelte";
  import { isoDay, moment } from "../lib/format";
  import UpdateOffer from "./UpdateOffer.svelte";

  let { desk }: { desk: Desk } = $props();
  const last = $derived(desk.chart?.candles.at(-1)?.time);
  const sample = $derived(desk.settings?.sample_data);
</script>

<footer class="mono">
  <span><span class={sample ? "WAIT" : "up"}>●</span> {sample ? "Sample data, not market prices" : "Twelve Data"}</span>
  {#if last}<span>Last closed bar {isoDay(last)}</span>{/if}
  <span>{desk.nextRun ? `Next run ${moment(desk.nextRun)}` : "Scheduled runs off"}</span>
  <span aria-live="polite">{desk.busy ? `${desk.busy}…` : ""}</span>
  <span class="problems" role="alert">{desk.problems.join(" · ")}</span>
  <span>{desk.settings?.model}</span>
  <UpdateOffer api={desk.api} />
</footer>

<style>
  footer { height: 24px; flex: none; display: flex; align-items: center; gap: 20px; padding: 0 12px; background: var(--surface); border-top: 1px solid var(--line); color: var(--muted); font-size: 11px; white-space: nowrap; }
  .problems { flex: 1; overflow: hidden; text-overflow: ellipsis; color: var(--sell); }
  footer :global(> button) { height: 20px; font-size: 11px; }
</style>
