<script lang="ts">
  import Chart from "../components/Chart.svelte";
  import ChatPanel from "../components/ChatPanel.svelte";
  import Legend from "../components/Legend.svelte";
  import NewsPanel from "../components/NewsPanel.svelte";
  import NewsStrip from "../components/NewsStrip.svelte";
  import SignalLog from "../components/SignalLog.svelte";
  import SignalPanel from "../components/SignalPanel.svelte";
  import type { Desk, Tab } from "../lib/desk.svelte";
  import { timeframeName } from "../lib/format";
  import type { Timeframe } from "../lib/types";

  let { desk }: { desk: Desk } = $props();
  const timeframes: Timeframe[] = ["15min", "1h", "4h", "1day", "1week"];
  const tabs: [Tab, string][] = [["signal", "Signal"], ["news", "News"], ["chat", "Ask Claude"]];
  const show = $state({ sma: true, volume: true, rsi: true });
  const drawings = $derived(desk.drawings.filter((d) => d.shown).map((d) => d.drawing));
  const followed = $derived(desk.settings?.instruments.find((i) => i.symbol === desk.symbol)?.strategy ?? "");
  const market = $derived(desk.rows.find((r) => r.symbol === desk.symbol)?.class);
  const toggles = $derived(
    [["sma", "Indicators"], ["volume", "Volume"], ["rsi", `RSI ${desk.chart?.rsi_period ?? 14}`]] as const,
  );
</script>

<div class="centre">
  <div class="toolbar ph">
    <strong>{desk.symbol}</strong>
    <span class="muted market">{market}</span>
    <span class="rule"></span>
    {#each timeframes as id (id)}
      <button class="tf quiet" aria-pressed={desk.timeframe === id} onclick={() => desk.show(desk.symbol, id)}>{timeframeName(id)}</button>
    {/each}
    <span class="rule"></span>
    {#each toggles as [key, name] (key)}
      <button class="toggle" aria-pressed={show[key]} onclick={() => (show[key] = !show[key])}>{name}</button>
    {/each}
    <span class="spacer"></span>
    {#if desk.symbol}
      <label class="muted">Strategy
        <select disabled={desk.busy !== ""} value={followed} onchange={(e) => desk.follow(desk.symbol, e.currentTarget.value || null)}>
          <option value="">Built-in trend rule</option>
          {#each desk.settings?.strategies ?? [] as s (s.name)}<option>{s.name}</option>{/each}
        </select>
      </label>
    {/if}
  </div>
  {#if desk.agenda}<NewsStrip agenda={desk.agenda} />{/if}
  <div class="chart">
    {#if desk.chart}
      <Chart view={desk.chart} {drawings} show={{ sma: show.sma, volume: show.volume, rsi: show.rsi }} />
      <Legend view={desk.chart} sma={show.sma} rsi={show.rsi} />
    {:else}
      <p class="muted empty">No chart yet. Fetch candles, or turn on sample data in Settings.</p>
    {/if}
  </div>
  {#if desk.chart && desk.tab !== "chat"}<SignalLog view={desk.chart} />{/if}
</div>
<aside aria-label="Inspector">
  <div class="tabs" role="tablist">
    {#each tabs as [id, name] (id)}
      <button role="tab" class="quiet" aria-selected={desk.tab === id} onclick={() => (desk.tab = id)}>{name}</button>
    {/each}
  </div>
  <div class="content">
    {#if desk.tab === "signal"}<SignalPanel {desk} />{:else if desk.tab === "news"}<NewsPanel {desk} />{:else}<ChatPanel {desk} />{/if}
  </div>
</aside>

<style>
  .centre { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .toolbar { height: 36px; justify-content: flex-start; background: var(--surface); }
  .toolbar strong { font-size: 13px; }
  .market { text-transform: capitalize; }
  .rule { width: 1px; height: 18px; background: var(--line); }
  .spacer { flex: 1; }
  select { height: 24px; max-width: 260px; margin-left: 4px; color: var(--ink); }
  .tf { height: 24px; padding: 0 8px; }
  .tf[aria-pressed="true"] { background: var(--raised); font-weight: 600; }
  .toggle { height: 24px; padding: 0 8px; border-color: transparent; }
  .toggle[aria-pressed="true"] { border-color: var(--control-line); }
  .chart { flex: 1; min-height: 0; position: relative; display: flex; flex-direction: column; }
  .empty { padding: 12px; }
  aside { width: 340px; flex: none; display: flex; flex-direction: column; overflow: hidden; background: var(--surface); border-left: 1px solid var(--line); }
  .tabs { display: flex; height: 36px; flex: none; border-bottom: 1px solid var(--line); }
  .tabs button { flex: 1; height: 100%; font-weight: 600; color: var(--muted); border-width: 0 0 2px; border-radius: 0; }
  .tabs button[aria-selected="true"] { color: var(--ink); border-bottom-color: var(--brand); }
  .content { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; }
</style>
