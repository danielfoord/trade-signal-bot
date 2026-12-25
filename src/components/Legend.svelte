<script lang="ts">
  import { percent, price } from "../lib/format";
  import type { ChartView } from "../lib/types";

  let { view, strategy, sma, rsi }: { view: ChartView; strategy: { fast: number; slow: number; rsi_period: number }; sma: boolean; rsi: boolean } =
    $props();
  const last = $derived(view.candles.at(-1)!);
  const change = $derived(last.close - (view.candles.at(-2)?.close ?? last.close));
  const tone = $derived(change < 0 ? "down" : "up");
</script>

<div class="legend mono">
  <div>
    O <span class={tone}>{price(last.open)}</span>&ensp;H <span class={tone}>{price(last.high)}</span>&ensp;L
    <span class={tone}>{price(last.low)}</span>&ensp;C <span class={tone}>{price(last.close)}</span>&ensp;<span class={tone}
      >{percent((change / (last.close - change)) * 100, 2)}</span
    >{#if last.volume > 0}&ensp;Vol {(last.volume / 1_000_000).toFixed(1)}M{/if}
  </div>
  {#if sma}
    <div>
      <span class="fast">SMA {strategy.fast} {price(view.fast.at(-1))}</span>
      <span class="slow">SMA {strategy.slow} {price(view.slow.at(-1))}</span>
    </div>
  {/if}
</div>
{#if rsi}
  <div class="pane mono"><span class="muted">RSI {strategy.rsi_period}</span> {view.rsi.at(-1)?.toFixed(1) ?? "–"}</div>
{/if}

<style>
  /* Over the top of the RSI pane: its height and the time axis under it. */
  .pane { position: absolute; left: 8px; bottom: 114px; z-index: 3; pointer-events: none; font-size: 11px; }
  .legend { position: absolute; left: 8px; top: 6px; z-index: 3; pointer-events: none; font-size: 11px; }
  .fast { color: var(--brand); }
  .slow { color: var(--warn); margin-left: 12px; }
</style>
