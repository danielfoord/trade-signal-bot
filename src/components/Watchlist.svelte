<script lang="ts">
  import type { Desk } from "../lib/desk.svelte";
  import { badge, percent, price, sparkline } from "../lib/format";

  let { desk }: { desk: Desk } = $props();
  const chart = $derived(desk.chart);
  const strategy = $derived(desk.settings?.strategy);
  const cost = $derived(desk.settings?.instruments.find((i) => i.symbol === desk.symbol)?.cost_bps);
  const word = (row: (typeof desk.rows)[number]) => (row.vetoed ? "VETOED" : (row.action ?? ""));
</script>

<aside aria-label="Watchlist">
  <div class="ph">
    <h2>Watchlist</h2>
    <button class="add" aria-label="Add instrument" onclick={() => (desk.screen = "settings")}>+</button>
  </div>
  {#each desk.rows as row (row.symbol)}
    <button class="row quiet" aria-pressed={row.symbol === desk.symbol} onclick={() => desk.show(row.symbol, desk.timeframe)}>
      <span>
        <span class="symbol">{row.symbol}</span>
        <span class="tag {word(row) || 'muted'}">{word(row) ? badge(word(row)) : "No data"}</span>
      </span>
      <svg viewBox="0 0 52 20" width="52" height="20" aria-hidden="true">
        <path d={sparkline(row.recent, 52, 18)} fill="none" stroke={(row.change_pct ?? 0) < 0 ? "var(--sell)" : "var(--buy)"} />
      </svg>
      <span class="num">
        <span>{price(row.price)}</span>
        <span class="change {(row.change_pct ?? 0) < 0 ? 'down' : 'up'}">{percent(row.change_pct, 2)}</span>
      </span>
    </button>
  {:else}
    <p class="muted empty">Nothing on the watchlist. Add instruments in Settings.</p>
  {/each}
  <span class="spacer"></span>
  {#if chart && strategy}
    <div class="ph inputs"><h2>Rule inputs · {chart.symbol}</h2></div>
    <div class="mono values">
      <div class="kv"><span class="muted">SMA {strategy.fast}</span><span>{price(chart.fast.at(-1))}</span></div>
      <div class="kv"><span class="muted">SMA {strategy.slow}</span><span>{price(chart.slow.at(-1))}</span></div>
      <div class="kv"><span class="muted">RSI {strategy.rsi_period}</span><span>{chart.rsi.at(-1)?.toFixed(1) ?? "–"}</span></div>
      <div class="kv"><span class="muted">ATR 14</span><span>{price(chart.atr, chart.fast.at(-1))}</span></div>
      <div class="kv"><span class="muted">Cost</span><span>{cost ?? "–"} bps</span></div>
    </div>
  {/if}
</aside>

<style>
  aside { width: 232px; flex: none; display: flex; flex-direction: column; overflow: auto; background: var(--surface); border-right: 1px solid var(--line); }
  .add { height: 22px; padding: 0 7px; }
  .row { flex: none; display: grid; grid-template-columns: 1fr 52px 70px; gap: 8px; align-items: center; height: auto; padding: 7px 10px; border-width: 0 0 1px; border-radius: 0; border-color: var(--line); text-align: left; }
  .row[aria-pressed="true"] { background: var(--raised); box-shadow: inset 2px 0 0 var(--brand); }
  .row span > span { display: block; }
  .symbol { font-weight: 600; font-size: 12.5px; }
  .tag { font-size: 10.5px; font-weight: 600; }
  .num { text-align: right; }
  .change { font-size: 11px; }
  .empty { padding: 0 10px; }
  .spacer { flex: 1; }
  .inputs { border-top: 1px solid var(--line); }
  .values { padding: 6px 10px 10px; }
</style>
