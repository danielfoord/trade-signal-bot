<script lang="ts">
  import { onMount } from "svelte";
  import Problems from "./components/Problems.svelte";
  import StatusBar from "./components/StatusBar.svelte";
  import TopBar from "./components/TopBar.svelte";
  import Watchlist from "./components/Watchlist.svelte";
  import type { Api } from "./lib/api";
  import { Desk, type Screen, type Tab } from "./lib/desk.svelte";
  import Backtest from "./screens/Backtest.svelte";
  import Rotation from "./screens/Rotation.svelte";
  import Scorecard from "./screens/Scorecard.svelte";
  import Settings from "./screens/Settings.svelte";
  import Strategies from "./screens/Strategies.svelte";
  import Terminal from "./screens/Terminal.svelte";

  let { api }: { api: Api } = $props();
  // svelte-ignore state_referenced_locally
  const desk = new Desk(api);

  let dark = $state(window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true);
  $effect(() => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  });

  const nav: { name: string; screen: Screen; tab?: Tab; icon: string }[] = [
    { name: "Terminal", screen: "terminal", tab: "signal", icon: "M6 4v3M6 17v3M12 3v4M12 15v3M18 6v3M18 18v3M4 7h4v10H4zM10 7h4v8h-4zM16 9h4v9h-4z" },
    { name: "Claude drawings", screen: "terminal", tab: "chat", icon: "M4 5h16v11H10l-5 4v-4H4zM8 12l3-3 2 2 3-3" },
    { name: "Strategies", screen: "strategies", icon: "M5 5h5v5H5zM14 14h5v5h-5zM10 7.5h6.5V14" },
    { name: "Rotation", screen: "rotation", icon: "M4 11a8 8 0 0113.7-4.7L20 9M20 4v5h-5M20 13a8 8 0 01-13.7 4.7L4 15M4 20v-5h5" },
    { name: "Backtest", screen: "backtest", icon: "M4 4v16h16M7 15l4-5 3 3 5-7" },
    { name: "Scorecard", screen: "scorecard", icon: "M5 4h14v16H5zM8 9h8M8 13h8M8 17h5" },
    { name: "Settings", screen: "settings", icon: "M4 7h9M17 7h3M4 17h3M11 17h9M13 7a2 2 0 104 0 2 2 0 10-4 0M7 17a2 2 0 104 0 2 2 0 10-4 0" },
  ];
  const current = (item: (typeof nav)[number]) =>
    desk.screen === item.screen && (!item.tab || (item.tab === "chat") === (desk.tab === "chat"));

  function go(item: (typeof nav)[number]) {
    desk.screen = item.screen;
    if (item.tab) desk.tab = item.tab;
  }

  onMount(() => {
    void desk.start();
    const stop = api.onRunFinished((problems) => void desk.runFinished(problems));
    return () => void stop.then((s) => s());
  });
</script>

<div class="window">
  <TopBar {desk} bind:dark />
  <Problems {desk} />
  <div class="body">
    <nav aria-label="Main">
      {#each nav as item (item.name)}
        <button class="quiet" aria-current={current(item) ? "page" : undefined} aria-label={item.name} onclick={() => go(item)}>
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={item.icon} /></svg>
          <span class="tip" aria-hidden="true">{item.name}</span>
        </button>
      {/each}
    </nav>
    {#if desk.screen === "terminal"}
      <Watchlist {desk} />
      <Terminal {desk} />
    {:else if desk.screen === "strategies"}
      <Strategies {desk} />
    {:else if desk.screen === "rotation"}
      <Rotation {desk} />
    {:else if desk.screen === "backtest"}
      <Backtest {desk} />
    {:else if desk.screen === "scorecard"}
      <Scorecard {desk} />
    {:else}
      <Settings {desk} />
    {/if}
  </div>
  <StatusBar {desk} />
</div>

<style>
  .window { display: flex; flex-direction: column; height: 100%; }
  .body { flex: 1; min-height: 0; display: flex; }
  nav { width: 48px; flex: none; display: flex; flex-direction: column; align-items: center; gap: 4px; padding-top: 6px; background: var(--surface); border-right: 1px solid var(--line); }
  nav button { position: relative; width: 40px; height: 40px; padding: 0; display: flex; align-items: center; justify-content: center; border-radius: 4px; color: var(--muted); }
  nav button[aria-current="page"] { background: var(--raised); color: var(--ink); box-shadow: inset 2px 0 0 var(--brand); }
  /* Shown at once, where a title attribute waits. */
  .tip { position: absolute; left: calc(100% + 8px); z-index: 10; padding: 4px 8px; border: 1px solid var(--line); border-radius: 3px; background: var(--raised); color: var(--ink); pointer-events: none; visibility: hidden; }
  nav button:hover .tip, nav button:focus-visible .tip { visibility: visible; }
</style>
