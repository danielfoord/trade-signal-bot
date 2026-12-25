<script lang="ts">
  import { utc } from "../lib/format";
  import type { Backtest } from "../lib/types";

  // The strategy against buy and hold, with the drawdown underneath, on labelled axes.
  let { curve }: { curve: Backtest["curve"] } = $props();
  let width = $state(1000);
  let height = $state(400);
  const AXIS = 56;
  const UNDER = 124;
  const plot = $derived(Math.max(1, width - AXIS));
  const top = $derived(Math.max(40, height - UNDER));
  const values = $derived(curve.flatMap((p) => [p.strategy_pct, p.buy_hold_pct]));
  const low = $derived(Math.min(0, ...values) - 3);
  const high = $derived(Math.max(0, ...values) + 3);
  const deepest = $derived(Math.min(-1, ...curve.map((p) => -p.drawdown_pct)));
  const x = (i: number) => (i * plot) / Math.max(1, curve.length - 1);
  const y = (v: number) => ((high - v) / (high - low)) * top;
  const under = (v: number) => top + 18 + (v / deepest) * 80;
  const path = (at: (i: number) => number) => curve.map((_, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${at(i).toFixed(1)}`).join("");
  const step = $derived([1, 2, 5, 10, 20, 25, 50, 100, 250, 500].find((s) => (high - low) / s <= 6) ?? 1000);
  const grid = $derived(Array.from({ length: Math.ceil((high - low) / step) }, (_, i) => Math.ceil(low / step) * step + i * step).filter((v) => v <= high && y(v) > 12));
  const dates = $derived(
    Array.from({ length: 6 }, (_, i) => Math.round(((i + 0.5) / 6) * (curve.length - 1))).map((i) => ({
      i,
      text: curve[i] ? utc(curve[i].time).toLocaleDateString("en-GB", { month: "short", year: "numeric" }) : "",
    })),
  );
</script>

<div bind:clientWidth={width} bind:clientHeight={height}>
  <svg viewBox="0 0 {width} {height}" role="img" aria-label="Equity curve and drawdown" class="mono">
    {#each grid as v (v)}
      <path class="grid" d="M0 {y(v)}H{plot}" />
      <text x={plot + 8} y={y(v) + 4}>{v > 0 ? "+" : ""}{v}%</text>
    {/each}
    <path class="hold" d={path((i) => y(curve[i]!.buy_hold_pct))} />
    <path class="rule" d={path((i) => y(curve[i]!.strategy_pct))} />
    <path class="grid" d="M0 {top + 18}H{width}" />
    <path class="drawdown" d="M0 {top + 18}{path((i) => under(-curve[i]!.drawdown_pct)).replace('M', 'L')}L{plot} {top + 18}Z" />
    <text x="8" y={top + 92}>Drawdown</text>
    <text x={plot + 8} y={under(deepest) + 4}>{deepest.toFixed(0)}%</text>
    {#each dates as d (d.i)}<text x={x(d.i)} y={height - 6} text-anchor="middle">{d.text}</text>{/each}
  </svg>
</div>

<style>
  div { flex: 1; min-height: 0; overflow: hidden; }
  svg { display: block; width: 100%; height: 100%; font-size: 11px; }
  text { fill: var(--muted); }
  path { fill: none; }
  .grid { stroke: var(--line); }
  .hold { stroke: var(--muted); stroke-dasharray: 4 3; }
  .rule { stroke: var(--brand); stroke-width: 1.75; }
  .drawdown { fill: var(--sell); opacity: 0.3; }
</style>
