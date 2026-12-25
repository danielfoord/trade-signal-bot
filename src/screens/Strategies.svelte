<script lang="ts">
  import reference from "../../docs/strategy-code.md?raw";
  import Markdown from "../components/Markdown.svelte";
  import OperandField from "../components/OperandField.svelte";
  import type { Desk } from "../lib/desk.svelte";
  import { minutesOf, percent, timeframeName, timeframes, withinTheDay } from "../lib/format";
  import type * as T from "../lib/types";

  let { desk }: { desk: Desk } = $props();
  /** Large, so it is only loaded where code is shown. */
  const editor = import("../components/CodeEditor.svelte");
  let wish = $state("");
  // svelte-ignore state_referenced_locally
  let symbol = $state(desk.symbol);
  // svelte-ignore state_referenced_locally
  let timeframe = $state<T.Timeframe>(desk.timeframe);
  let stats = $state.raw<T.Stats | null>(null);
  /** What the figures are for: the strategy may have changed since. */
  let tested = $state("");
  /** What was last done with the strategy. */
  let done = $state("");

  /** Whether the code of a strategy made of conditions is looked at. */
  let reading = $state(false);
  /** That code. */
  let shown = $state("");
  let fault = $state.raw<T.Fault | null>(null);
  let checked = $state(false);

  const editing = $derived(desk.editing);
  const coded = $derived(editing?.rules.code !== undefined);
  const saved = $derived(desk.settings?.strategies ?? []);
  const busy = $derived(desk.busy !== "");
  const followers = (name: string) => (desk.settings?.instruments ?? []).filter((i) => i.strategy === name).map((i) => i.symbol);
  const parts: [T.Part, string, string][] = [
    ["open_long", "Buy when", "all of these hold"],
    ["close_long", "Close the long when", "any of these holds"],
    ["open_short", "Sell short when", "all of these hold"],
    ["close_short", "Close the short when", "any of these holds"],
  ];
  const comparisons: [T.Comparison, string][] = [["above", "is above"], ["below", "is below"], ["crosses_above", "crosses above"], ["crosses_below", "crosses below"]];
  const figures = $derived(
    stats
      ? [
          ["Net return", percent(stats.total_return_pct)],
          ["Buy and hold", percent(stats.buy_hold_pct)],
          ["Max drawdown", `${Math.abs(stats.max_drawdown_pct).toFixed(1)}%`],
          ["Sharpe", stats.sharpe.toFixed(2)],
          ["Trades", String(stats.trades)],
          ["Win rate", `${stats.win_rate_pct.toFixed(0)}%`],
          ["Profit factor", stats.profit_factor?.toFixed(2) ?? "–"],
        ]
      : [],
  );

  const START = `// Buys a breakout in an uptrend, and sells under the 50-bar average.
fn candle() {
    if position == LONG {
        return if close < sma(50) { FLAT } else { LONG };
    }
    if close > highest_high(20) && close > sma(200) { return LONG; }
    FLAT
}
`;

  /** Checks the code a moment after the last change to it. */
  $effect(() => {
    if (editing?.rules.code === undefined) return;
    const rules = rulesNow();
    let stale = false;
    checked = false;
    const wait = setTimeout(async () => {
      const found = await desk.api.checkStrategy(rules).catch((e) => ({ line: 0, column: 0, message: String(e) }));
      if (stale) return;
      fault = found;
      checked = true;
    }, 400);
    return () => {
      stale = true;
      clearTimeout(wait);
    };
  });

  /** Keeps the code beside the conditions up to date with them. */
  $effect(() => {
    if (!reading || !editing || coded) return;
    const rules = rulesNow();
    let stale = false;
    desk.api.strategyCode(rules).then(
      (written) => { if (!stale) shown = written.code ?? ""; },
      (e) => { if (!stale) desk.problems = [String(e)]; },
    );
    return () => { stale = true; };
  });

  /** A name that no strategy has yet. */
  function free(name: string) {
    const taken = new Set([...saved, ...desk.presets].map((s) => s.name));
    const cut = name.slice(0, 50);
    let next = cut;
    for (let n = 2; taken.has(next); n++) next = `${cut} ${n}`;
    return next;
  }

  /** Opens a copy of a strategy as code of the user's own. None is the built-in rule. */
  const copyAsCode = (rules: T.Rules | null) =>
    desk.attempt("Writing the code", async () => {
      const copy = await desk.api.strategyCode(rules);
      edit({ ...copy, name: free(copy.name || "My strategy") }, "");
    });

  function edit(rules: T.Rules, name: string) {
    fault = null;
    checked = false;
    desk.editing = { rules: structuredClone($state.snapshot(rules)) as T.Rules, saved: name, notes: "" };
    stats = null;
    tested = done = "";
    if (withinTheDay(rules) && minutesOf(timeframe) > 30) timeframe = "15min";
  }

  /** Opens one from the list, to be tested on something it is made for. */
  function pick(rules: T.Rules, name: string) {
    timeframe = desk.timeframe;
    reading = false;
    const instruments = desk.settings?.instruments ?? [];
    if (rules.session === "london" && instruments.find((i) => i.symbol === symbol)?.class === "stock")
      symbol = instruments.find((i) => i.class !== "stock")?.symbol ?? symbol;
    edit(rules, name);
  }

  const blank = (): T.Rules => ({ name: "", stop_pct: 0, target_pct: 0, day_trade: false, session: "new_york", open_long: [], close_long: [], open_short: [], close_short: [] });
  const rulesNow = () => $state.snapshot(desk.editing!.rules) as T.Rules;

  const draft = () =>
    desk.attempt(desk.editing ? "Claude is changing the strategy" : "Claude is writing the strategy", async () => {
      const before = desk.editing;
      const answer = await desk.api.draftStrategy(wish.trim(), before ? rulesNow() : null);
      // Something else was opened in the meantime.
      if (before !== desk.editing) return;
      edit(answer.rules, before?.saved ?? "");
      desk.editing!.notes = answer.notes;
      wish = "";
    });

  const test = () =>
    desk.attempt("Backtesting", async () => {
      stats = null;
      tested = "";
      if (coded && (fault = await desk.api.checkStrategy(rulesNow()))) throw `The code has a fault${fault.line ? ` on line ${fault.line}` : ""}: ${fault.message}`;
      stats = (await desk.api.backtest(symbol, timeframe, null, rulesNow())).stats;
      tested = `${symbol} ${timeframeName(timeframe)} · ${stats.bars} bars · run at ${new Date().toLocaleTimeString("en-GB")}`;
    });

  async function save() {
    const rules = rulesNow();
    rules.name = rules.name.trim();
    if (await desk.saveStrategy(rules, desk.editing!.saved)) {
      desk.editing!.saved = desk.editing!.rules.name = rules.name;
      done = "Saved.";
    }
  }

  const exportIt = () =>
    desk.attempt("Exporting", async () => {
      done = "";
      done = `Written to ${await desk.api.exportMql5(rulesNow())}`;
    });
</script>

{#snippet session()}
  {#if editing}
    <label class="cap">Session
      <select bind:value={editing.rules.session}><option value="new_york">New York</option><option value="london">London</option></select>
    </label>
  {/if}
{/snippet}

{#snippet help()}
  <details><summary>What the code can use</summary><Markdown text={reference.replace(/^# .*\n/, "")} open={(url) => void desk.openLink(url)} /></details>
{/snippet}

<aside class="list" aria-label="Your strategies">
  <div class="ph"><h2>Your strategies</h2><span class="new"><button class="add" aria-label="New strategy" title="New, from conditions" disabled={busy} onclick={() => pick(blank(), "")}>+</button><button class="add" title="New, written in code" disabled={busy} onclick={() => pick({ ...blank(), code: START }, "")}>+ Code</button></span></div>
  {#each saved as s (s.name)}
    <button class="row quiet" disabled={busy} aria-pressed={editing?.saved === s.name} onclick={() => pick(s, s.name)}>
      <span class="name">{s.name}</span><span class="muted">{followers(s.name).join(", ") || "Not in use"}</span>
    </button>
  {:else}
    <p class="muted empty">None yet. Describe one to Claude, or start from one below.</p>
  {/each}
  <div class="ph start"><h2>Start from</h2></div>
  <button class="row quiet" disabled={busy} onclick={() => copyAsCode(null)}><span class="name">Built-in trend rule</span></button>
  {#each desk.presets as p (p.name)}
    <button class="row quiet" disabled={busy} onclick={() => pick(p, "")}><span class="name">{p.name}</span></button>
  {/each}
</aside>

<div class="centre">
  <form class="wish" onsubmit={(e) => { e.preventDefault(); void draft(); }}>
    <label class="cap" for="wish">{editing ? "Ask Claude to change it" : "Describe a strategy to Claude"}</label>
    <div class="ask">
      <textarea id="wish" rows="2" bind:value={wish} placeholder={coded || editing?.rules.pullback ? "Only trade in the first two hours, and stop after two losses in a day" : editing ? "Add a 2% stop, and only buy above the 200-bar average" : "Buy when RSI drops under 30 in an uptrend, sell when it recovers, 3% stop"}></textarea>
      <button class="primary" disabled={busy || !wish.trim()}>{desk.busy.startsWith("Claude is") ? "Claude is writing…" : editing ? "Change with Claude" : "Draft with Claude"}</button>
    </div>
  </form>
  {#if editing}
    <form class="editor" onsubmit={(e) => { e.preventDefault(); void save(); }}>
      {#if editing.notes}<p class="notes">{editing.notes}</p>{/if}
      <div class="fields">
        <label class="cap wide">Name<input required maxlength="60" bind:value={editing.rules.name} /></label>
        {#if coded}
          {@render session()}
        {:else if editing.rules.pullback}
          <label class="cap">Direction
            <select bind:value={editing.rules.pullback.sides}><option value="both">Long and short</option><option value="long">Long only</option><option value="short">Short only</option></select>
          </label>
          <label class="cap">Take profit, × risk<input class="mono" type="number" step="any" min="0.5" max="10" required bind:value={editing.rules.pullback.target_r} /></label>
          <label class="cap">When VWAP leaves yesterday's
            <select bind:value={editing.rules.pullback.bias}><option value="block">Don't trade against it</option><option value="require">Only trade with it</option><option value="off">Ignore it</option></select>
          </label>
        {:else}
        <label class="cap">Stop loss %<input class="mono" type="number" step="any" min="0" max="99" required bind:value={editing.rules.stop_pct} /></label>
        <label class="cap">Take profit %<input class="mono" type="number" step="any" min="0" max="1000" required bind:value={editing.rules.target_pct} /></label>
        <label class="check"><input type="checkbox" bind:checked={editing.rules.day_trade} /> One trade a day, closed before the session ends</label>
        {@render session()}
        {/if}
      </div>
      {#if !coded}
        <div class="views" role="group" aria-label="Show">
          <button type="button" aria-pressed={!reading} onclick={() => (reading = false)}>{editing.rules.pullback ? "Settings" : "Conditions"}</button>
          <button type="button" aria-pressed={reading} onclick={() => (reading = true)}>Code</button>
        </div>
      {/if}
      {#if coded}
        {#await editor then { default: CodeEditor }}<CodeEditor label="Code" code={editing.rules.code ?? ""} fault={checked ? fault : null} onchange={(code) => { if (editing) editing.rules.code = code; }} />{/await}
        <p class={["state", { down: checked && fault }]} role="status">{!checked ? "Checking…" : fault ? `${fault.line ? `Line ${fault.line}: ` : ""}${fault.message}` : "No faults found."}</p>
        {@render help()}
      {:else if reading}
        <div class="ph bare"><span class="muted">This is what it does, written out. Edit a copy to change anything in it.</span><button type="button" class="primary" disabled={busy} onclick={() => copyAsCode(rulesNow())}>Duplicate and edit</button></div>
        {#await editor then { default: CodeEditor }}<CodeEditor label="Code" code={shown} readonly />{/await}
        {@render help()}
      {:else if editing.rules.pullback}
        <section class="about" aria-label="How it trades">
          <p>Buys a dip to the day's VWAP in an uptrend, and sells short a rise to it in a downtrend. The stop is one band beyond the VWAP and moves to the entry price after a gain of 1× the risk. It leaves after two closes on the wrong side of the VWAP, and trades twice a day at most.</p>
          <p class="muted">After GlowVwap by blitz_algo on TradingView, with the author's default settings. Made for 5m and 15m candles of instruments with volume. Here the stop and target are judged at candle closes, not in between.</p>
        </section>
      {:else}
      {#each parts as [part, title, how] (part)}
        <section aria-label={title}>
          <div class="ph"><h2>{title}</h2><span class="muted">{how}</span></div>
          {#each editing.rules[part] as condition, i (condition)}
            <div class="condition">
              <OperandField bind:operand={condition.left} label="{title}, {i + 1}, left" />
              <select aria-label="{title}, {i + 1}, comparison" bind:value={condition.is}>{#each comparisons as [id, name] (id)}<option value={id}>{name}</option>{/each}</select>
              <OperandField bind:operand={condition.right} label="{title}, {i + 1}, right" />
              <button type="button" class="quiet" onclick={() => editing?.rules[part].splice(i, 1)}>Remove</button>
            </div>
          {/each}
          <button type="button" class="text more" disabled={editing.rules[part].length >= 8} onclick={() => editing?.rules[part].push({ left: { kind: "close" }, is: "above", right: { kind: "sma", period: 50 } })}>Add condition</button>
        </section>
      {/each}
      {/if}
      <div class="actions">
        {#if editing.saved}<button type="button" class="quiet" disabled={busy} onclick={() => desk.deleteStrategy(editing.saved)}>Delete</button>{/if}
        <span class="done" role="status">{done}</span>
        {#if coded}<span class="muted">Strategies in code can't go to MQL5 yet.</span>{/if}
        <button type="button" disabled={busy || coded} onclick={exportIt}>Export to MQL5</button>
        <button class="primary" disabled={busy}>Save strategy</button>
      </div>
    </form>
  {:else}
    <p class="muted empty">Pick a strategy on the left, start a new one with +, or have Claude write it.</p>
  {/if}
</div>

{#if editing}
  <aside class="side" aria-label="Test and use">
    <div class="ph"><h2>Test it</h2></div>
    <div class="box">
      <div class="pick">
        <select aria-label="Instrument" bind:value={symbol}>{#each desk.rows as row (row.symbol)}<option>{row.symbol}</option>{/each}</select>
        <select aria-label="Timeframe" bind:value={timeframe}>{#each timeframes as t (t)}<option value={t}>{timeframeName(t)}</option>{/each}</select>
        <button disabled={busy} onclick={test}>Backtest</button>
      </div>
      <p class="mono" aria-live="polite">{tested}</p>
      {#each figures as [name, value] (name)}<div class="kv"><span class="muted">{name}</span><span class="mono">{value}</span></div>{/each}
      {#if stats?.trades === 0}<p class="muted">Its conditions to open never held on these candles.</p>{:else if stats && stats.trades < 30}<p class="muted">{stats.trades} trades is a small sample.</p>{/if}
    </div>
    <div class="ph"><h2>Use it for</h2></div>
    <div class="box">
      {#if editing.saved}
        {#each desk.settings?.instruments ?? [] as i (i.symbol)}
          <label class="check"><input type="checkbox" disabled={busy} checked={i.strategy === editing.saved} onchange={(e) => desk.follow(i.symbol, e.currentTarget.checked ? editing.saved : null)} />
            {i.symbol}{#if i.strategy !== editing.saved}<span class="muted">{i.strategy ?? "Built-in trend rule"}</span>{/if}
          </label>
        {/each}
      {:else}
        <p class="muted">Save it first, then choose what follows it.</p>
      {/if}
    </div>
  </aside>
{/if}

<style>
  .list { width: 232px; flex: none; overflow: auto; background: var(--surface); border-right: 1px solid var(--line); }
  .add { height: 22px; padding: 0 7px; }
  .new { display: flex; gap: 4px; }
  .views { display: flex; }
  .views button { border-radius: 0; margin-left: -1px; }
  .views button:first-child { border-radius: 3px 0 0 3px; margin-left: 0; }
  .views button:last-child { border-radius: 0 3px 3px 0; }
  .views button[aria-pressed="true"] { background: var(--raised); font-weight: 600; }
  .bare { border: 0; padding: 0; }
  .state { margin: -4px 0 0; }
  details { max-width: 820px; }
  summary { cursor: pointer; color: var(--brand); padding: 4px 0; }
  .row { display: block; width: 100%; height: auto; padding: 8px 10px; border-width: 0 0 1px; border-radius: 0; border-color: var(--line); text-align: left; white-space: normal; }
  .row span { display: block; }
  .row[aria-pressed="true"] { background: var(--raised); box-shadow: inset 2px 0 0 var(--brand); }
  .name { font-weight: 600; overflow-wrap: anywhere; }
  .start { border-top: 1px solid var(--line); margin-top: 12px; }
  .empty { padding: 0 12px; }
  .centre { flex: 1; min-width: 0; overflow: auto; }
  .wish { padding: 10px 12px; background: var(--surface); border-bottom: 1px solid var(--line); }
  .ask { display: flex; gap: 8px; align-items: flex-end; margin-top: 4px; }
  textarea { flex: 1; min-width: 0; resize: vertical; font: inherit; color: inherit; padding: 6px 10px; border: 1px solid var(--control-line); border-radius: 3px; background: var(--bg); }
  .editor { padding: 12px; display: flex; flex-direction: column; gap: 12px; }
  .notes { margin: 0; padding-left: 10px; border-left: 2px solid var(--claude); white-space: pre-wrap; }
  .fields { display: flex; flex-wrap: wrap; gap: 12px; align-items: flex-end; }
  .fields .cap input { display: block; margin-top: 4px; width: 100px; font-size: 12px; font-weight: 400; letter-spacing: 0; text-transform: none; color: var(--ink); }
  .fields .cap select { display: block; margin-top: 4px; font-size: 12px; font-weight: 400; letter-spacing: 0; text-transform: none; color: var(--ink); }
  .fields .wide input { width: 260px; }
  .check { display: flex; align-items: center; gap: 8px; min-height: 28px; }
  .check .muted { margin-left: auto; text-align: right; }
  section { background: var(--surface); border: 1px solid var(--line); border-radius: 4px; }
  .about { padding: 0 12px; max-width: 720px; }
  .condition { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 6px 10px; border-bottom: 1px solid var(--line); }
  .condition .quiet { margin-left: auto; }
  .more { margin: 8px 10px; }
  .actions { display: flex; align-items: center; gap: 8px; }
  .done { flex: 1; text-align: right; overflow-wrap: anywhere; }
  .side { width: 300px; flex: none; overflow: auto; background: var(--surface); border-left: 1px solid var(--line); }
  .box { padding: 8px 12px; }
  .pick { display: flex; gap: 6px; }
  .pick select:first-child { flex: 1; }
</style>
