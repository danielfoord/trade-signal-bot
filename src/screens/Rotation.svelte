<script lang="ts">
  import { onMount } from "svelte";
  import Equity from "../components/Equity.svelte";
  import type { Desk } from "../lib/desk.svelte";
  import { isoDay, percent } from "../lib/format";
  import type * as T from "../lib/types";

  let { desk }: { desk: Desk } = $props();
  let view = $state.raw<T.Rotation | null>(null);
  let hold = $state(3);
  let cost = $state(10);
  let symbols = $state("");
  /** Why the rest of the candles come later. */
  let waiting = $state("");
  let gone = false;

  const NAMES: Record<string, string> = {
    SPY: "US large companies", QQQ: "Nasdaq 100", IWM: "US small companies", EFA: "Developed markets", EEM: "Emerging markets",
    TLT: "Long US government bonds", GLD: "Gold", DBC: "Commodities", VNQ: "US property",
  };
  const MOVES = { buy: "▲ BUY", keep: "■ KEEP", sell: "▼ SELL" };
  const TONES = { buy: "BUY", keep: "HOLD", sell: "SELL" };
  const busy = $derived(desk.busy !== "" || waiting !== "");
  const against = $derived(view?.settings.symbols[0] ?? "");
  const cash = $derived(view?.held ? view.shares - view.held.length : 0);
  const month = (date: string, year = true) => new Date(`${date}T00:00:00Z`).toLocaleDateString("en-GB", { month: year ? "long" : "short", year: "numeric", timeZone: "UTC" });
  const list = (names: string[]) => names.join(", ") || "cash";
  const figures = (track: T.Track): [string, string, string][] => [
    ["Return a year", percent(track.yearly_pct), percent(track.hold_yearly_pct)],
    ["In total", percent(track.total_pct), percent(track.hold_total_pct)],
    ["Worst drop", `${track.worst_drop_pct.toFixed(1)}%`, `${track.hold_worst_drop_pct.toFixed(1)}%`],
  ];

  async function load() {
    view = await desk.api.rotation();
    ({ hold, cost_bps: cost } = view.settings);
    symbols = view.settings.symbols.join(" ");
  }

  /** Free data plans let 8 downloads a minute through, so it goes on after a minute for as long as that helps. */
  async function update() {
    let again = false;
    await desk.attempt("Getting the funds' candles", async () => {
      const done = await desk.api.updateRotation();
      await load();
      again = done.left.length > 0 && done.downloaded > 0;
      if (again) waiting = `${done.left.length} more to get. Your data plan allows a few a minute, so the rest follows in a minute.`;
      else desk.problems = done.problems.map((p) => `${p.about}: ${p.message}`);
    });
    if (!again) return;
    await new Promise((next) => setTimeout(next, 61_000));
    waiting = "";
    if (!gone) await update();
  }

  const change = (edit: (rotation: T.RotationSettings) => void) =>
    desk.attempt("Saving", async () => {
      const settings = await desk.api.settings();
      edit(settings.rotation);
      await desk.api.saveSettings(settings);
      await load();
    });

  async function turn(on: boolean) {
    await change((r) => { r.on = on; });
    if (on && !desk.problems.length) await update();
  }

  const save = () =>
    change((r) => {
      r.hold = hold;
      r.cost_bps = cost;
      r.symbols = symbols.toUpperCase().split(/[\s,]+/).filter(Boolean);
    });

  onMount(() => {
    void desk.attempt("Loading", load);
    const stop = desk.api.onRotationRecorded(() => void load());
    return () => {
      gone = true;
      void stop.then((s) => s());
    };
  });
</script>

{#snippet track(title: string, t: T.Track)}
  <div class="ph"><h2>{title}</h2><span class="muted">{t.from ? `from ${month(t.from, false)}` : ""}</span></div>
  <table class="figures">
    <thead><tr><th></th><th>Rotation</th><th>{against}</th></tr></thead>
    <tbody>{#each figures(t) as [name, own, other] (name)}<tr><td class="muted">{name}</td><td class="num">{own}</td><td class="num muted">{other}</td></tr>{/each}</tbody>
  </table>
{/snippet}

<div class="centre">
  <div class="top">
    <div class="now">
      <h2>{view ? month(view.month) : "This month"}</h2>
      {#if view?.held}
        <p class="holding">Hold {list(view.held)}</p>
        <p class="muted">{view.held.length ? `1/${view.shares} of the money in each${cash ? `, ${cash}/${view.shares} in cash` : ""}. ` : ""}{view.recorded ? `On record since ${isoDay(view.recorded)}.` : view.sample ? "Sample data: nothing goes on record." : "Not on record: rotation is off."}</p>
      {:else if view}
        <p class="holding">Candles needed</p>
        <p class="muted">Get the funds' candles to see what to hold.</p>
      {/if}
    </div>
    <label class="check"><input type="checkbox" disabled={busy || !view} checked={view?.settings.on ?? false} onchange={(e) => turn(e.currentTarget.checked)} /> Record it, and tell me each month</label>
    <button class="primary" disabled={busy || !view || view.sample || !view.behind.length} onclick={update}>{view && !view.sample && !view.behind.length ? "Candles up to date" : "Get candles"}</button>
  </div>
  {#if waiting}<p class="waiting" role="status">{waiting}</p>{/if}
  {#if view}
    <div class="lists">
      <section aria-label="What to change">
        <div class="ph"><h2>What to change</h2><span class="muted">at the month's first open</span></div>
        <table>
          <tbody>
            {#each view.changes as c (c.symbol)}<tr><td class="symbol">{c.symbol}</td><td class="l muted">{NAMES[c.symbol] ?? ""}</td><td class={TONES[c.move]}>{MOVES[c.move]}</td></tr>{:else}<tr><td class="muted">Nothing to hold or to sell.</td></tr>{/each}
          </tbody>
        </table>
        <p class="muted note">Level the shares again each month. If a month began now it would hold {list(view.ahead)}.</p>
      </section>
      <section aria-label="Ranking">
        <div class="ph"><h2>Ranking</h2><span class="muted">before the month began</span></div>
        <table>
          <thead><tr><th>Fund</th><th>Momentum</th><th class="l">Trend</th><th class="l"></th></tr></thead>
          <tbody>
            {#each view.ranks as r (r.symbol)}
              <tr><td class="symbol" title={NAMES[r.symbol]}>{r.symbol}</td><td class="num {r.score_pct == null ? 'muted' : r.score_pct < 0 ? 'down' : 'up'}">{percent(r.score_pct)}</td><td class="l">{r.score_pct == null ? "–" : r.rising ? "Up" : "Down"}</td><td class="l">{r.held ? "● Held" : ""}</td></tr>
            {/each}
          </tbody>
        </table>
      </section>
    </div>
    {#if view.backtest.curve.length}
      <div class="curve">
        <div class="ph"><h2>Backtest</h2><span class="mono"><span class="key">━ Rotation</span>&ensp;<span class="muted">┄ {against} held throughout</span></span></div>
        <Equity curve={view.backtest.curve} />
      </div>
    {/if}
  {/if}
</div>
<aside aria-label="Results and settings">
  {#if view}
    {#if view.result.from}{@render track("On record", view.result)}{/if}
    {@render track("Backtest", view.backtest)}
    <p class="muted note">Costs included, tax left out. Past results don't promise future ones.</p>
    <div class="ph"><h2>How it works</h2></div>
    <p class="muted note">Each month it ranks the funds by their average return over 3, 6 and 12 months and holds the best {view.settings.hold}. The share of one that has fallen, or is under its 200-day average, stays in cash. It never goes short.</p>
    <div class="ph"><h2>Settings</h2></div>
    <form onsubmit={(e) => { e.preventDefault(); void save(); }}>
      <label class="cap">Funds<textarea rows="2" class="mono" required bind:value={symbols}></textarea></label>
      <div class="pair">
        <label class="cap">Hold at once<input class="mono" type="number" min="1" max="20" required bind:value={hold} /></label>
        <label class="cap">Cost a trade, bps<input class="mono" type="number" step="any" min="0" max="1000" required bind:value={cost} /></label>
      </div>
      <button disabled={busy}>Save</button>
      {#if view.recorded}<p class="muted">Changes count from next month: this one is on record.</p>{/if}
    </form>
    {#if view.backtest.months.length}
      <div class="ph"><h2>Months</h2><span class="muted">newest first · backtest</span></div>
      <table>
        <tbody>{#each view.backtest.months.slice(-24).reverse() as m (m.month)}<tr><td class="mono">{m.month.slice(0, 7)}</td><td class="l held">{list(m.held)}</td><td class="num {m.return_pct < 0 ? 'down' : 'up'}">{percent(m.return_pct)}</td></tr>{/each}</tbody>
      </table>
    {/if}
  {/if}
</aside>

<style>
  .centre { flex: 1; min-width: 0; display: flex; flex-direction: column; overflow: auto; }
  .top { display: flex; align-items: center; gap: 16px; padding: 12px 16px; background: var(--surface); border-bottom: 1px solid var(--line); }
  .now { flex: 1; }
  .now p { margin: 0; }
  .now .holding { font-size: 20px; line-height: 30px; font-weight: 600; }
  .check { display: flex; align-items: center; gap: 8px; }
  .waiting { margin: 0; padding: 8px 16px; background: var(--raised); border-bottom: 1px solid var(--line); }
  .lists { display: grid; grid-template-columns: 1fr 1fr; gap: 1px; background: var(--line); border-bottom: 1px solid var(--line); }
  section { background: var(--surface); }
  .symbol { font-weight: 600; }
  .note { padding: 0 12px; }
  .curve { flex: 1; min-height: 300px; display: flex; flex-direction: column; }
  .key { color: var(--brand); }
  aside { width: 320px; flex: none; overflow: auto; background: var(--surface); border-left: 1px solid var(--line); }
  .held { white-space: normal; }
  form { padding: 10px 12px; display: flex; flex-direction: column; gap: 10px; align-items: flex-start; }
  form label { width: 100%; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; width: 100%; }
  form p { margin: 0; }
  textarea, form input { display: block; width: 100%; margin-top: 4px; font-size: 12px; font-weight: 400; letter-spacing: 0; color: var(--ink); }
  textarea { resize: vertical; padding: 6px 10px; border: 1px solid var(--control-line); border-radius: 3px; background: var(--bg); }
</style>
