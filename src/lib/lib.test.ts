import { describe, expect, it } from "vitest";
import { Desk } from "./desk.svelte";
import { fakeApi } from "./fake";
import { headline, percent, price, sparkline, utc } from "./format";
import { overlays } from "./overlays";
import type { ChartView, Signal } from "./types";

describe("format", () => {
  it("shows prices and changes", () => {
    expect([price(null), price(1.2345678), price(231.5)]).toEqual(["–", "1.23457", "231.50"]);
    expect([percent(null), percent(2.34), percent(-1, 2)]).toEqual(["–", "+2.3%", "-1.00%"]);
  });

  it("reads times as UTC", () => {
    expect(utc("2026-01-02T03:04:05").toISOString()).toBe("2026-01-02T03:04:05.000Z");
  });

  it("says wait for news and vetoed for Claude", () => {
    const signal = { action: "HOLD", vetoed: false, held_for: null } as Signal;
    expect(headline(signal)).toBe("HOLD");
    expect(headline({ ...signal, vetoed: true })).toBe("VETOED");
    expect(headline({ ...signal, vetoed: true, action: "SELL" })).toBe("SELL");
    expect(headline({ ...signal, held_for: "USD CPI" })).toBe("WAIT");
  });

  it("draws a line through values", () => {
    expect(sparkline([1], 10, 10)).toBe("");
    expect(sparkline([1, 2], 10, 10)).toBe("M0.0 10.0L10.0 0.0");
  });
});

describe("overlays", () => {
  it("turns drawings into lines, segments and markers", () => {
    const drawn = overlays([
      { kind: "level", label: "a", price: 1 },
      { kind: "zone", label: "b", low: 1, high: 2 },
      { kind: "marker", label: "c", at: "2026-01-01T00:00:00", price: 3 },
      { kind: "trendline", label: "d", from: "2026-01-03T00:00:00", from_price: 3, to: "2026-01-01T00:00:00", to_price: 1 },
      { kind: "trendline", label: "e", from: "2026-01-01T00:00:00", from_price: 1, to: "2026-01-01T00:00:00", to_price: 2 },
    ]);
    expect([drawn.lines.length, drawn.markers.length, drawn.segments.length]).toEqual([3, 1, 1]);
    expect(drawn.segments[0]!.points[0].value).toBe(1);
  });
});

describe("desk", () => {
  const ready = async () => {
    const api = fakeApi();
    const desk = new Desk(api);
    await desk.start();
    return { api, desk };
  };

  it("opens on the first instrument", async () => {
    const { desk } = await ready();
    expect([desk.symbol, desk.chart?.symbol, desk.problems]).toEqual(["AAPL", "AAPL", []]);
  });

  it("keeps talk and drawings with their chart", async () => {
    const { desk } = await ready();
    await desk.ask("levels?");
    await desk.ask("   ");
    expect([desk.turns.length, desk.drawings.length]).toEqual([1, 1]);
    await desk.show("EUR/USD", "1day");
    expect([desk.turns.length, desk.drawings.length]).toEqual([0, 0]);
  });

  it("drops the answer for a chart that is no longer shown", async () => {
    const { api, desk } = await ready();
    let release!: (view: ChartView) => void;
    const slow = await api.chart("AAPL", "1day");
    const quick = api.chart;
    api.chart = () => new Promise((done) => (release = done));
    const first = desk.show("XAU/USD", "1day");
    await new Promise((done) => setTimeout(done));
    api.chart = quick;
    await desk.show("EUR/USD", "1day");
    release(slow);
    await first;
    expect(desk.chart?.symbol).toBe("EUR/USD");
  });

  it("keeps the chart's timeframe until the one in Settings changes", async () => {
    const { api, desk } = await ready();
    await desk.show("AAPL", "1h");
    await desk.runFinished([]);
    expect([desk.timeframe, desk.chart?.timeframe]).toEqual(["1h", "1h"]);
    await api.saveSettings({ ...(await api.settings()), timeframe: "4h" });
    await desk.reload();
    expect([desk.timeframe, desk.chart?.timeframe]).toEqual(["4h", "4h"]);
  });

  it("reads the news and reports what goes wrong", async () => {
    const { api, desk } = await ready();
    await desk.readNews(false);
    expect(desk.sentiment?.mood).toBe("bullish");
    api.fetchAndAnalyse = async () => ({ report: [], problems: [{ about: "AAPL", message: "no" }] });
    await desk.fetchAndAnalyse();
    expect(desk.problems).toEqual(["AAPL: no"]);
    api.chart = async () => Promise.reject("no candles");
    await desk.show("EUR/USD", "1h");
    expect([desk.chart, desk.problems, desk.busy]).toEqual([null, ["no candles"], ""]);
  });
});
