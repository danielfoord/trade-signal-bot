<script lang="ts">
  import { tick } from "svelte";
  import Markdown from "./Markdown.svelte";
  import type { Desk } from "../lib/desk.svelte";
  import { timeframeName } from "../lib/format";

  let { desk }: { desk: Desk } = $props();
  let question = $state("");
  const suggestions = ["Mark support and resistance", "Draw the trend", "Show the demand zone"];

  let thread = $state<HTMLElement>();
  // Follows the answer as it grows, unless the reader has scrolled up.
  $effect.pre(() => {
    void [desk.asking?.reply, desk.turns.length];
    if (!thread || thread.scrollHeight - thread.scrollTop - thread.clientHeight > 40) return;
    const following = thread;
    void tick().then(() => (following.scrollTop = following.scrollHeight));
  });

  async function send(text: string) {
    question = "";
    // Nobody should have to type it again.
    if (!(await desk.ask(text)) && !question) question = text;
  }
</script>

<div class="thread" aria-live="polite" aria-busy={desk.asking !== null} bind:this={thread}>
  {#each desk.turns as turn, i (i)}
    <p class="question">{turn.question}</p>
    <div class="reply"><Markdown text={turn.reply} open={(url) => desk.openLink(url)} />{#if turn.added}<div class="mono claude added">{turn.added}</div>{/if}</div>
  {/each}
  {#if desk.asking}
    <p class="question">{desk.asking.question}</p>
    <div class="reply"><Markdown text={desk.asking.reply || "…"} open={(url) => desk.openLink(url)} /></div>
  {/if}
</div>
<div class="section">
  <h2>Drawings on chart</h2>
  {#each desk.drawings as drawn, i (i)}
    <button class="layer quiet" aria-pressed={drawn.shown} onclick={() => (drawn.shown = !drawn.shown)}>
      <span><span class="claude">◆</span> {drawn.drawing.label}</span>
      <span class="muted">{drawn.shown ? "Shown" : "Hidden"}</span>
    </button>
  {/each}
  <button class="text clear" onclick={() => (desk.drawings = [])}>Clear all</button>
</div>
<div class="section">
  <div class="chips">
    {#each suggestions as s (s)}<button class="chip" disabled={desk.busy !== ""} onclick={() => send(s)}>{s}</button>{/each}
  </div>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      void send(question);
    }}
  >
    <input bind:value={question} placeholder="Ask about {desk.symbol} {timeframeName(desk.timeframe)}" aria-label="Message Claude" maxlength="2000" />
    <button class="primary" disabled={desk.busy !== ""}>Send</button>
  </form>
  <p class="muted note">Claude sees closed candles and indicators. It can draw, not trade.</p>
</div>

<style>
  .thread { flex: 1; min-height: 0; overflow: auto; padding: 12px; display: flex; flex-direction: column; gap: 10px; line-height: 18px; }
  .question { align-self: flex-end; max-width: 88%; margin: 0; background: var(--raised); border-radius: 4px; padding: 7px 10px; white-space: pre-wrap; }
  .reply { border-left: 2px solid var(--claude); padding-left: 10px; }
  .added { font-size: 11px; margin-top: 4px; }
  .section { padding: 8px 12px; border-top: 1px solid var(--line); }
  .layer { display: flex; justify-content: space-between; align-items: center; width: 100%; height: 26px; padding: 0; border-width: 0 0 1px; border-radius: 0; border-color: var(--line); }
  .clear { padding: 6px 0 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 8px; }
  .chip { height: 24px; border-radius: 999px; }
  form { display: flex; gap: 6px; }
  form input { flex: 1; }
  .note { font-size: 11px; margin: 6px 0 0; }
</style>
