<script lang="ts">
  import type { Desk } from "../lib/desk.svelte";
  import Mark from "./Mark.svelte";

  let { desk, dark = $bindable() }: { desk: Desk; dark: boolean } = $props();
  let wanted = $state("");
  const today = new Date().toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });

  function find(event: SubmitEvent) {
    event.preventDefault();
    const row = desk.rows.find((r) => r.symbol.startsWith(wanted.trim().toUpperCase()));
    if (row && wanted.trim()) {
      desk.screen = "terminal";
      void desk.show(row.symbol, desk.timeframe);
      wanted = "";
    }
  }
</script>

<header>
  <Mark />
  <span class="wordmark">Signal Desk</span>
  <span class="rule"></span>
  <form onsubmit={find}><input bind:value={wanted} placeholder="Search symbol" aria-label="Search symbol" /></form>
  <span class="muted">Alerts only · no orders are placed</span>
  <span class="spacer"></span>
  <span class="mono muted">{today}</span>
  <button onclick={() => (dark = !dark)}>{dark ? "Light" : "Dark"}</button>
  <button class="primary" disabled={desk.busy !== ""} onclick={() => desk.fetchAndAnalyse()}>Fetch and analyse</button>
</header>

<style>
  header { height: 44px; flex: none; display: flex; align-items: center; gap: 14px; padding: 0 12px 0 14px; background: var(--surface); border-bottom: 1px solid var(--line); }
  .wordmark { font: 700 14px "Space Grotesk", sans-serif; margin-left: -6px; }
  .rule { width: 1px; height: 22px; background: var(--line); }
  input { width: 200px; }
  .spacer { flex: 1; }
</style>
