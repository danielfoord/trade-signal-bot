<script lang="ts">
  import { onMount } from "svelte";
  import type { Desk } from "../lib/desk.svelte";
  import { badge, headline, isoDay, percent, timeframeName } from "../lib/format";
  import type * as T from "../lib/types";

  let { desk }: { desk: Desk } = $props();
  let view = $state.raw<T.Scorecard | null>(null);
  const HORIZON = 10;
  const card = $derived(view?.card);
  const both = $derived(card && card.agreed.count > 0 && card.disagreed.count > 0 ? card.agreed.mean_pct - card.disagreed.mean_pct : null);
  const tone = (v: number | null | undefined) => (v == null ? "muted" : v < 0 ? "down" : "up");

  onMount(() =>
    void desk.attempt("Scoring", async () => {
      view = await desk.api.scorecard(HORIZON);
    }),
  );
</script>

<div class="centre">
  {#if view && card}
    <div class="stats">
      {#each [["Claude agreed", card.agreed], ["Claude disagreed", card.disagreed]] as const as [name, group] (name)}
        <div>
          <h2>{name}</h2>
          <p class="figure mono {group.count ? tone(group.mean_pct) : 'muted'}">{group.count ? percent(group.mean_pct, 2) : "–"}</p>
          <p class="muted">Average after {HORIZON} bars · {group.count} signals</p>
        </div>
      {/each}
      <div>
        <h2>Difference</h2>
        <p class="figure mono">{both == null ? "–" : `${both > 0 ? "+" : ""}${both.toFixed(2)} pts`}</p>
        <p class="muted">{view.conclusive ? "Enough signals of each kind" : "Too few signals to draw a conclusion"}</p>
      </div>
      <div>
        <h2>Reviewed</h2>
        <p class="figure mono">{view.rows.length}</p>
        <p class="muted">Forward signals only, never backfilled</p>
      </div>
    </div>
    <div class="ph journal"><h2>Journal</h2><span class="muted">Newest first · before costs</span></div>
    <section>
      <table>
        <thead><tr><th>Bar</th><th class="l">Instrument</th><th class="l">TF</th><th class="l">Signal</th><th class="l">Claude</th><th class="l">Confidence</th><th>After {HORIZON} bars</th></tr></thead>
        <tbody>
          {#each view.rows as { signal, after_pct } (signal.symbol + signal.timeframe + signal.time)}
            <tr>
              <td class="mono">{isoDay(signal.time)}</td>
              <td class="l symbol">{signal.symbol}</td>
              <td class="l">{timeframeName(signal.timeframe)}</td>
              <td class="l {headline(signal)}">{badge(headline(signal))}</td>
              <td class="l claude">{signal.review?.verdict === "agree" ? "Agreed" : "Disagreed"}</td>
              <td class="l capitalise">{signal.review?.confidence}</td>
              <td class="num {tone(after_pct)}">{after_pct == null ? "pending" : percent(after_pct, 2)}</td>
            </tr>
          {:else}
            <tr><td colspan="7" class="muted">No reviewed signals yet.</td></tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
</div>

<style>
  .centre { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .stats { display: grid; grid-template-columns: repeat(4, 1fr); gap: 1px; background: var(--line); border-bottom: 1px solid var(--line); }
  .stats div { background: var(--surface); padding: 12px 16px; }
  .stats p { margin: 0; }
  .stats .figure { font-size: 24px; line-height: 32px; }
  .journal { background: var(--surface); }
  section { flex: 1; min-height: 0; overflow: auto; background: var(--surface); }
  .symbol { font-weight: 600; }
  .capitalise { text-transform: capitalize; }
</style>
