<script lang="ts">
  import { onMount } from "svelte";
  import type { Desk } from "../lib/desk.svelte";
  import { minutesOf, timeframeName, timeframes } from "../lib/format";
  import type * as T from "../lib/types";

  let { desk }: { desk: Desk } = $props();
  let draft = $state<T.Settings | null>(null);
  let have = $state<Map<T.Secret, boolean>>(new Map());
  let typed = $state<Record<T.Secret, string>>({ twelve_data_key: "", webhook_url: "" });
  let saved = $state("");
  let signedIn = $state(false);
  /** What the button says while a sign-in is under way. */
  let signingIn = $state("");

  const secrets: [T.Secret, string][] = [["twelve_data_key", "Twelve Data API key"], ["webhook_url", "Slack or Discord webhook"]];
  const impacts: [T.Impact, string][] = [["high", "Red"], ["medium", "Orange"], ["low", "Yellow"], ["holiday", "Holidays"]];
  /** What scheduled runs ask of Twelve Data in a day: one request for each symbol and candle. */
  const requests = $derived(draft ? Math.ceil(1440 / minutesOf(draft.timeframe)) * draft.instruments.length : 0);
  const rules: [keyof T.Settings["strategy"], string][] = [["fast", "Fast average (bars)"], ["slow", "Slow average (bars)"], ["rsi_period", "RSI period (bars)"], ["rsi_max_long", "RSI ceiling for longs"], ["rsi_min_short", "RSI floor for shorts"]];

  onMount(() =>
    void desk.attempt("Loading", async () => {
      draft = await desk.api.settings();
      have = new Map(await desk.api.secretsSet());
      signedIn = await desk.api.signedIn();
    }),
  );

  function toggle(impact: T.Impact, on: boolean) {
    if (!draft) return;
    const rest = draft.news_guard.impacts.filter((i) => i !== impact);
    draft.news_guard.impacts = on ? [...rest, impact] : rest;
  }

  const save = () =>
    desk.attempt("Saving", async () => {
      saved = "";
      for (const [secret] of secrets) {
        if (typed[secret]) await desk.api.setSecret(secret, typed[secret]);
        typed[secret] = "";
      }
      await desk.api.saveSettings($state.snapshot(draft!));
      have = new Map(await desk.api.secretsSet());
      await desk.reload();
      saved = "Saved.";
    });

  const forget = (secret: T.Secret) =>
    desk.attempt("Saving", async () => {
      await desk.api.setSecret(secret, "");
      have = new Map(await desk.api.secretsSet());
    });

  const account = (act: () => Promise<void>) =>
    desk.attempt("Signing in", async () => {
      signingIn = "Signing in…";
      try {
        await act();
        signedIn = await desk.api.signedIn();
      } finally {
        signingIn = "";
      }
    });

  const signIn = () =>
    account(() =>
      desk.api.signIn((step) => {
        if (step === "in_browser") signingIn = "Finish in your browser…";
        else signingIn = `Downloading the sign-in tool… ${step.downloading == null ? "" : `${step.downloading}%`}`.trim();
      }),
    );

  function add() {
    draft?.instruments.push({ symbol: "", class: "stock", cost_bps: 10, financing_bps: 0 });
  }
</script>

{#if draft}
  <form
    onsubmit={(e) => {
      e.preventDefault();
      void save();
    }}
  >
    <div class="column">
      <section>
        <div class="ph"><h2>Claude account</h2></div>
        <div class="box">
          {#if signedIn}
            <p>Signed in.</p>
            <button type="button" class="quiet" onclick={() => account(() => desk.api.signOut())}>Sign out</button>
          {:else}
            <button type="button" disabled={signingIn !== ""} onclick={signIn}>
              {signingIn || "Sign in to Claude"}
            </button>
            <p class="muted">The first time, this downloads Anthropic's command line tool. Requests use your API credits.</p>
          {/if}
        </div>
      </section>
      <section>
        <div class="ph"><h2>API keys and alerts</h2></div>
        <div class="box">
          {#each secrets as [id, name] (id)}
            <label class="field"><span class="muted">{name}</span>
              <input type="password" autocomplete="off" bind:value={typed[id]} placeholder={have.get(id) ? "Saved. Type to replace." : id === "webhook_url" ? "Optional" : "Not set"} />
              {#if have.get(id)}<button type="button" class="quiet" onclick={() => forget(id)}>Forget</button>{/if}
            </label>
          {/each}
          <p class="muted">Keys are stored in your system keychain, not in the settings file.</p>
        </div>
      </section>
      <section>
        <div class="ph"><h2>Schedule</h2></div>
        <div class="box">
          <label class="check"><input type="checkbox" bind:checked={draft.auto_run} /> Run after each bar closes, while the app is open</label>
          <label class="check"><input type="checkbox" bind:checked={draft.notify} /> Desktop notification on buy or sell</label>
          <label class="check"><input type="checkbox" bind:checked={draft.sample_data} /> Sample data (made up, nothing is journalled)</label>
        </div>
      </section>
      <section>
        <div class="ph"><h2>News</h2></div>
        <div class="box">
          <label class="check"><input type="checkbox" bind:checked={draft.news_guard.enabled} /> No new trades around scheduled news</label>
          <div class="impacts">
            {#each impacts as [id, name] (id)}
              <label class="check"><input type="checkbox" checked={draft.news_guard.impacts.includes(id)} onchange={(e) => toggle(id, e.currentTarget.checked)} /><span class="impact {id}"></span>{name}</label>
            {/each}
          </div>
          <label class="field"><span class="muted">Minutes before</span><input type="number" min="0" max="1440" bind:value={draft.news_guard.minutes_before} /></label>
          <label class="field"><span class="muted">Minutes after</span><input type="number" min="0" max="1440" bind:value={draft.news_guard.minutes_after} /></label>
          <label class="check"><input type="checkbox" bind:checked={draft.news_in_review} /> Claude reads the news before reviewing a signal</label>
        </div>
      </section>
    </div>
    <div class="column">
      <section>
        <div class="ph"><h2>Built-in rule and data</h2></div>
        <div class="box">
          <label class="field"><span class="muted">Timeframe</span>
            <select bind:value={draft.timeframe}>
              {#each timeframes as t (t)}<option value={t}>{timeframeName(t)}</option>{/each}
            </select>
          </label>
          {#if requests > 800}
            <p class="muted">Scheduled runs at {timeframeName(draft.timeframe)} ask Twelve Data for candles {requests.toLocaleString("en-GB")} times a day. Its free plan allows 800.</p>
          {/if}
          {#each rules as [key, name] (key)}
            <label class="field"><span class="muted">{name}</span><input type="number" bind:value={draft.strategy[key]} /></label>
          {/each}
          <label class="field"><span class="muted">Candles to download</span><input type="number" bind:value={draft.history} /></label>
          <label class="field"><span class="muted">Claude model</span><input bind:value={draft.model} /></label>
        </div>
      </section>
      <section>
        <div class="ph"><h2>Instruments</h2></div>
        <div class="box">
          <table>
            <thead><tr><th>Symbol</th><th class="l">Class</th><th>Cost bps</th><th>Financing bps/day</th><th class="l">Shorts</th><th></th></tr></thead>
            <tbody>
              {#each draft.instruments as instrument, i (i)}
                <tr>
                  <td><input bind:value={instrument.symbol} aria-label="Symbol" required /></td>
                  <td class="l"><select bind:value={instrument.class} aria-label="Market"><option value="stock">Stock</option><option value="forex">Forex</option><option value="commodity">Commodity</option></select></td>
                  <td><input class="mono" type="number" step="0.1" bind:value={instrument.cost_bps} aria-label="Cost" /></td>
                  <td><input class="mono" type="number" step="0.1" bind:value={instrument.financing_bps} aria-label="Financing" /></td>
                  <td class="l"><input type="checkbox" checked={instrument.short ?? instrument.class !== "stock"} onchange={(e) => (instrument.short = e.currentTarget.checked)} aria-label="May go short" /></td>
                  <td><button type="button" class="quiet" onclick={() => draft?.instruments.splice(i, 1)}>Remove</button></td>
                </tr>
              {/each}
            </tbody>
          </table>
          <p><button type="button" onclick={add}>Add instrument</button></p>
        </div>
      </section>
    </div>
    <div class="actions"><span role="status">{saved}</span><button class="primary">Save changes</button></div>
  </form>
{/if}

<style>
  form { flex: 1; min-width: 0; padding: 12px; display: grid; grid-template-columns: 1fr 1fr; gap: 12px; align-content: start; overflow: auto; }
  .column { display: flex; flex-direction: column; gap: 12px; }
  section { background: var(--surface); border: 1px solid var(--line); border-radius: 4px; }
  .box { padding: 8px 12px; }
  .field { display: grid; grid-template-columns: 180px 1fr auto; align-items: center; gap: 12px; padding: 4px 0; }
  .check { display: flex; align-items: center; gap: 8px; padding: 5px 0; }
  .impacts { display: flex; gap: 16px; }
  td input:not([type="checkbox"]) { width: 100%; min-width: 60px; }
  .actions { grid-column: 1 / -1; display: flex; justify-content: flex-end; align-items: center; gap: 12px; }
</style>
