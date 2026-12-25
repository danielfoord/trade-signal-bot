<script lang="ts">
  import { badge, isoDay, moment, percent, price, timeframeName } from "../lib/format";
  import type { ChartView } from "../lib/types";

  let { view, strategy }: { view: ChartView; strategy: { fast: number; slow: number } } = $props();
  const marks = $derived([...view.marks].reverse());
  const intraday = $derived(view.timeframe !== "1day" && view.timeframe !== "1week");
</script>

<section aria-label="Signal log">
  <div class="ph">
    <h2>Signal log · {view.symbol} {timeframeName(view.timeframe)}</h2>
    <span class="muted">Rule signals on the chart; result 10 bars later, before costs</span>
  </div>
  <table>
    <thead><tr><th>Bar</th><th class="l">Signal</th><th>Close</th><th>RSI</th><th>Trigger</th><th>After 10 bars</th></tr></thead>
    <tbody>
      {#each marks as m (m.time)}
        <tr>
          <td class="mono">{intraday ? moment(m.time) : isoDay(m.time)}</td>
          <td class="l {m.action}">{badge(m.action)}</td>
          <td class="num">{price(m.close)}</td>
          <td class="num">{m.rsi?.toFixed(1) ?? "–"}</td>
          <td>SMA {strategy.fast} crossed {m.action === "BUY" ? "above" : "below"} {strategy.slow}</td>
          <td class="num {m.after_pct == null ? 'muted' : m.after_pct < 0 ? 'down' : 'up'}">{m.after_pct == null ? "pending" : percent(m.after_pct, 2)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>

<style>
  section { height: 176px; flex: none; overflow: auto; background: var(--surface); border-top: 1px solid var(--line); }
</style>
