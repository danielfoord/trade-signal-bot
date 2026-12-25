<script lang="ts">
  import {
    CandlestickSeries,
    createChart,
    createSeriesMarkers,
    HistogramSeries,
    LineSeries,
    LineStyle,
    type UTCTimestamp,
  } from "lightweight-charts";
  import { minutesOf, utc } from "../lib/format";
  import { lineColour, overlays } from "../lib/overlays";
  import type { ChartView, Drawing } from "../lib/types";

  let { view, drawings, show }: { view: ChartView; drawings: Drawing[]; show: { sma: boolean; volume: boolean; rsi: boolean } } = $props();
  let element: HTMLDivElement;

  const at = (time: string) => (utc(time).getTime() / 1000) as UTCTimestamp;

  // Rebuilt on every change: a few hundred candles cost nothing, and there is no state to fall out of step.
  $effect(() => {
    const colour = (name: string) => getComputedStyle(element).getPropertyValue(name).trim();
    const paint = () => {
      const chart = createChart(element, {
        autoSize: true,
        layout: {
          background: { color: colour("--bg") },
          textColor: colour("--muted"),
          fontFamily: "'IBM Plex Mono', monospace",
          fontSize: 11,
          attributionLogo: true,
          panes: { separatorColor: colour("--line"), separatorHoverColor: colour("--raised") },
        },
        grid: { vertLines: { color: colour("--line") }, horzLines: { color: colour("--line") } },
        timeScale: { timeVisible: minutesOf(view.timeframe) < 1440, borderColor: colour("--line"), rightOffset: 4 },
        rightPriceScale: { borderColor: colour("--line") },
      });
      const precision = (view.candles.at(-1)?.close ?? 100) < 10 ? 5 : 2;
      const candles = chart.addSeries(CandlestickSeries, {
        upColor: colour("--buy"),
        downColor: colour("--sell"),
        wickUpColor: colour("--buy"),
        wickDownColor: colour("--sell"),
        borderVisible: false,
        priceFormat: { type: "price", precision, minMove: 1 / 10 ** precision },
      });
      candles.setData(view.candles.map((c) => ({ ...c, time: at(c.time) })));
      // Forex has no volume to show.
      if (show.volume && view.candles.some((c) => c.volume > 0)) {
        const volume = chart.addSeries(HistogramSeries, { priceScaleId: "volume", priceLineVisible: false, lastValueVisible: false });
        chart.priceScale("volume").applyOptions({ scaleMargins: { top: 0.86, bottom: 0 } });
        volume.setData(view.candles.map((c) => ({ time: at(c.time), value: c.volume, color: `${colour(c.close >= c.open ? "--buy" : "--sell")}52` })));
      }
      const line = (values: (number | null)[], color: string, pane = 0) => {
        const series = chart.addSeries(LineSeries, { color, lineWidth: 1, priceLineVisible: false, lastValueVisible: false }, pane);
        // The piece that leaves a point has its colour: none across a gap.
        series.setData(
          values.flatMap((value, i) => (value == null ? [] : [{ time: at(view.candles[i]!.time), value, ...(values[i + 1] == null && { color: "transparent" }) }])),
        );
        return series;
      };
      if (show.sma) {
        view.lines.forEach((l, i) => line(l.values, colour(lineColour(i))));
      }
      if (show.rsi) {
        const rsi = line(view.rsi, colour("--brand"), 1);
        for (const level of [30, 70]) {
          rsi.createPriceLine({ price: level, color: colour("--line"), lineStyle: LineStyle.Dashed, lineWidth: 1, title: "" });
        }
        chart.panes()[1]?.setHeight(104);
      }
      const drawn = overlays(drawings);
      for (const l of drawn.lines) {
        candles.createPriceLine({ price: l.price, title: l.title, color: colour("--claude"), lineStyle: LineStyle.Dashed, lineWidth: 1 });
      }
      for (const segment of drawn.segments) {
        chart
          .addSeries(LineSeries, { color: colour("--claude"), lineWidth: 2, title: segment.title, lastValueVisible: false })
          .setData(segment.points.map((p) => ({ time: at(p.time), value: p.value })));
      }
      const first = view.candles[0]?.time ?? "";
      createSeriesMarkers(
        candles,
        [
          ...view.marks
            .filter((m) => m.time >= first)
            .map((m) => ({
              time: at(m.time),
              position: m.action === "BUY" ? ("belowBar" as const) : ("aboveBar" as const),
              shape: m.action === "BUY" ? ("arrowUp" as const) : ("arrowDown" as const),
              color: colour(m.action === "BUY" ? "--buy" : "--sell"),
              text: m.action,
            })),
          ...drawn.markers.map((m) => ({
            time: at(m.time),
            position: "atPriceMiddle" as const,
            price: m.price,
            shape: "circle" as const,
            color: colour("--claude"),
            text: m.text,
          })),
        ].sort((a, b) => a.time - b.time),
      );
      return chart;
    };
    let chart = paint();
    // The colours come from the theme.
    const theme = new MutationObserver(() => {
      chart.remove();
      chart = paint();
    });
    theme.observe(document.documentElement, { attributeFilter: ["data-theme"] });
    return () => {
      theme.disconnect();
      chart.remove();
    };
  });
</script>

<div bind:this={element} class="chart"></div>

<style>
  .chart { flex: 1; min-height: 0; }
  /* The chart library lays itself out with a table, which must not look like one of ours. */
  .chart :global(td) { height: 0; padding: 0; border: 0; }
</style>
