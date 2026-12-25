<script lang="ts">
  import type { Operand, OperandKind } from "../lib/types";

  let { operand = $bindable(), label }: { operand: Operand; label: string } = $props();
  const kinds: [OperandKind, string][] = [
    ["close", "Close"], ["open", "Open"], ["high", "High"], ["low", "Low"],
    ["sma", "Simple average"], ["ema", "Exponential average"], ["rsi", "RSI"],
    ["highest_high", "Highest high before"], ["lowest_low", "Lowest low before"],
    ["opening_high", "Opening range high"], ["opening_low", "Opening range low"], ["number", "Number"],
  ];
  const opening = $derived(operand.kind.startsWith("opening"));

  function choose(kind: OperandKind) {
    if (kind === "number") operand = { kind, value: 50 };
    else if (["open", "high", "low", "close"].includes(kind)) operand = { kind };
    else operand = { kind, period: kind.startsWith("opening") ? 30 : kind === "rsi" ? 14 : 20 };
  }
</script>

<span class="operand">
  <select aria-label={label} value={operand.kind} onchange={(e) => choose(e.currentTarget.value as OperandKind)}>
    {#each kinds as [id, name] (id)}<option value={id}>{name}</option>{/each}
  </select>
  {#if operand.kind === "number"}
    <input class="mono" type="number" step="any" required aria-label="{label}: number" bind:value={operand.value} />
  {:else if operand.period !== undefined}
    <input class="mono" type="number" min="1" max="1000" required aria-label="{label}: {opening ? 'minutes' : 'bars'}" bind:value={operand.period} />
    <span class="muted">{opening ? "min" : "bars"}</span>
  {/if}
</span>

<style>
  .operand { display: flex; align-items: center; gap: 4px; }
  input { width: 68px; }
</style>
