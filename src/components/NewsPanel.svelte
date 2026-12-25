<script lang="ts">
  import type { Desk } from "../lib/desk.svelte";
  import { moment } from "../lib/format";

  let { desk }: { desk: Desk } = $props();
  const read = $derived(desk.sentiment);
  const events = $derived(desk.agenda?.windows.map((w) => ({ ...w.event, blocks: w.blocks })) ?? []);
  const tone = { bullish: "up", neutral: "muted", bearish: "down" } as const;
</script>

<section>
<h2>Market sentiment</h2>
{#if read}
  <p class="big {tone[read.mood]}">{read.mood}</p>
  <p class="muted">{read.confidence} confidence · read {moment(read.at)}</p>
  <p>{read.summary}</p>
  <ul>
    {#each read.drivers as driver (driver.url)}
      <li>
        <span class={tone[driver.leaning]}>{driver.leaning}</span>
        <button class="text link" onclick={() => desk.openLink(driver.url)}>{driver.headline}</button>
        <span class="muted">{new URL(driver.url).hostname}</span>
      </li>
    {/each}
  </ul>
{:else}
  <p class="muted">The news hasn't been read for {desk.symbol}.</p>
{/if}
<button disabled={desk.busy !== "" || !desk.symbol} onclick={() => desk.readNews(read !== null)}>
  {desk.busy === "Reading the news" ? "Reading the news…" : read ? "Read again" : "Read the news"}
</button>
<p class="muted">Claude searches the web. Each reading costs API credit. Check the sources yourself.</p>

</section>
<section>
<h2>Calendar this week</h2>
{#each events as event (event.time + event.currency + event.title)}
  <p class="event">
    <span class="impact {event.impact}" title={event.impact}></span>
    <span class="num">{moment(event.time)}</span> {event.currency} {event.title}
    {#if event.blocks}<span class="muted">· blocks</span>{/if}
  </p>
{:else}
  <p class="muted">No events to show. With sample data or the guard off, the calendar isn't downloaded.</p>
{/each}
</section>

<style>
  .big { font-size: 24px; font-weight: 600; margin: 4px 0; text-transform: capitalize; }
  ul { padding-left: 16px; }
  section { padding: 12px; border-bottom: 1px solid var(--line); }
  .link { display: block; text-align: left; text-decoration: underline; white-space: normal; }
  .event { margin: 4px 0; }
</style>
