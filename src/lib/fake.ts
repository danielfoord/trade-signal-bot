// A program that isn't there, for tests and for looking at the screens in a browser. Every number is made up.

import glowCode from "../../src-tauri/domain/src/glow_vwap.rhai?raw";
import type { Api } from "./api";
import type * as T from "./types";

const DAY = 86_400_000;
const stamp = (ms: number) => new Date(ms).toISOString().slice(0, 19);

const BUILT_IN = "Built-in trend rule";
const RULE = "Long while SMA(20) is above SMA(50), otherwise short";

const breakout: T.Rules = {
  name: "30-minute opening range breakout",
  stop_pct: 0,
  target_pct: 0,
  day_trade: true,
  session: "new_york",
  open_long: [{ left: { kind: "close" }, is: "above", right: { kind: "opening_high", period: 30 } }],
  close_long: [{ left: { kind: "close" }, is: "below", right: { kind: "opening_low", period: 30 } }],
  open_short: [{ left: { kind: "close" }, is: "below", right: { kind: "opening_low", period: 30 } }],
  close_short: [{ left: { kind: "close" }, is: "above", right: { kind: "opening_high", period: 30 } }],
};

const noConditions = { stop_pct: 0, target_pct: 0, day_trade: false, session: "new_york", open_long: [], close_long: [], open_short: [], close_short: [] } satisfies Partial<T.Rules>;
const glow: T.Rules = { ...noConditions, name: "GlowVwap pullback", pullback: { sides: "both", bias: "block", target_r: 2 } };
const sampleCode = (rules: T.Rules | null) =>
  rules?.pullback
    ? `// ${rules.name}.\n\n${glowCode.replace("{SIDES}", rules.pullback.sides).replace("{BIAS}", rules.pullback.bias).replace("{TARGET}", String(rules.pullback.target_r))}`
    : `// ${rules?.name ?? BUILT_IN}.
// Sample code: the real one comes from the app.

const HOLD = 10; // candles

fn candle() {
    if position == LONG {
        return if bars_held >= HOLD { FLAT } else { LONG };
    }
    if close > highest_high(20) && close > sma(50) { return LONG; }
    FLAT
}
`;

export function fakeApi(now = Date.now()): Api {
  const candles: T.Candle[] = Array.from({ length: 160 }, (_, i) => {
    const at = (j: number) => 200 + 18 * Math.sin(j / 17) + 6 * Math.sin(j / 5) + j * 0.12;
    const open = at(i - 1);
    const close = at(i);
    return { time: stamp(now - (160 - i) * DAY), open, high: Math.max(open, close) + 1.6, low: Math.min(open, close) - 1.6, close, volume: 4_000_000 + Math.round(3_000_000 * Math.abs(Math.sin(i / 3))) };
  });
  const last = candles[candles.length - 1]!;
  const mean = (n: number) =>
    candles.map((_, i) => (i + 1 < n ? null : candles.slice(i + 1 - n, i + 1).reduce((s, c) => s + c.close, 0) / n));
  let settings: T.Settings = {
    model: "claude-sonnet-5-6",
    timeframe: "1day",
    history: 1500,
    auto_run: false,
    notify: true,
    sample_data: true,
    news_guard: { enabled: true, minutes_before: 30, minutes_after: 30, impacts: ["high", "medium"] },
    news_in_review: true,
    rotation: { on: false, hold: 3, cost_bps: 10, symbols: ["SPY", "QQQ", "IWM", "EFA", "EEM", "TLT", "GLD", "DBC", "VNQ"] },
    strategies: [],
    strategy: { fast: 20, slow: 50, rsi_period: 14, rsi_max_long: 70, rsi_min_short: 30 },
    instruments: [
      { symbol: "AAPL", class: "stock", cost_bps: 10, financing_bps: 0 },
      { symbol: "EUR/USD", class: "forex", cost_bps: 1.5, financing_bps: 0.8 },
      { symbol: "XAU/USD", class: "commodity", cost_bps: 3, financing_bps: 1.5 },
    ],
  };
  const followed = (symbol: string) => settings.instruments.find((i) => i.symbol === symbol)?.strategy ?? BUILT_IN;
  const described = (name: string) => [name === BUILT_IN ? RULE : "Sample description of the strategy"];
  const secrets = new Set<T.Secret>();
  let signedIn = false;
  const readings = new Map<string, T.Sentiment>();
  const signal = (symbol: string): T.Signal => ({
    symbol,
    timeframe: settings.timeframe,
    time: last.time,
    close: last.close,
    previous: "flat",
    stance: "long",
    action: "BUY",
    vetoed: false,
    held_for: null,
    review: {
      verdict: "agree",
      confidence: "medium",
      rationale: "Made-up review: the averages turned up together.",
      invalidation: "A close back under the slow average.",
      risks: ["This is sample data"],
    },
  });
  const stats: T.Stats = {
    bars: 110,
    total_return_pct: 8.4,
    cagr_pct: 1.7,
    buy_hold_pct: 6.1,
    max_drawdown_pct: 7.2,
    sharpe: 0.9,
    sortino: 1.2,
    trades: 6,
    win_rate_pct: 50,
    profit_factor: 1.6,
    time_in_market_pct: 58,
  };
  const event = (title: string, currency: string, impact: T.Impact, inHours: number): T.Window => {
    const at = now + inHours * 3_600_000;
    return {
      from: stamp(at - 1_800_000),
      to: stamp(at + 1_800_000),
      blocks: impact !== "low",
      event: { title, currency, impact, time: stamp(at) },
    };
  };

  return {
    settings: async () => structuredClone(settings),
    saveSettings: async (next) => {
      settings = structuredClone(next);
    },
    secretsSet: async () =>
      (["twelve_data_key", "webhook_url"] as const).map((s) => [s, secrets.has(s)]),
    setSecret: async (secret, value) => {
      if (value.trim()) secrets.add(secret);
      else secrets.delete(secret);
    },
    signedIn: async () => signedIn,
    signIn: async (onStep) => {
      for (const step of [{ downloading: null }, { downloading: 40 }, "in_browser"] as const) {
        onStep(step);
        await new Promise((next) => setTimeout(next, 20));
      }
      signedIn = true;
    },
    signOut: async () => {
      signedIn = false;
    },
    fetchAndAnalyse: async () => ({ report: [], problems: [] }),
    watchlist: async () =>
      settings.instruments.map((i, n) => ({
        symbol: i.symbol,
        class: i.class,
        price: last.close,
        change_pct: n === 1 ? -0.4 : 0.7,
        recent: candles.slice(-30).map((c) => c.close),
        action: n === 0 ? "BUY" : "HOLD",
        vetoed: false,
      })),
    chart: async (symbol, timeframe) => ({
      symbol,
      timeframe,
      candles,
      strategy: followed(symbol),
      rule: described(followed(symbol)),
      unfit: null,
      caveat: null,
      lines: [{ name: "SMA(20)", values: mean(20) }, { name: "SMA(50)", values: mean(50) }],
      rsi_period: 14,
      rsi: candles.map((_, i) => 50 + 18 * Math.sin(i / 9)),
      atr: 3.4,
      marks: [{ time: candles[120]!.time, action: "BUY", close: candles[120]!.close, rsi: 55, after_pct: 2.1 }],
      signal: signal(symbol),
      backtest: stats,
      sample: true,
    }),
    backtest: async (_symbol, _timeframe, _last, rules) => ({
      strategy: rules?.name ?? BUILT_IN,
      rule: described(rules?.name ?? BUILT_IN),
      caveat: null,
      stats,
      trades: [
        {
          side: "long",
          entry_time: candles[60]!.time,
          entry_price: candles[60]!.close,
          exit_time: candles[90]!.time,
          exit_price: candles[90]!.close,
          bars: 30,
          return_pct: 3.2,
          open: false,
        },
      ],
      curve: candles.slice(50).map((c, i) => ({ time: c.time, strategy_pct: i * 0.08, buy_hold_pct: i * 0.05, drawdown_pct: (i % 9) / 3 })),
    }),
    presets: async () => [structuredClone(breakout), structuredClone(glow)],
    strategyCode: async (rules) => ({ ...noConditions, name: rules?.name ?? BUILT_IN, session: rules?.session ?? "new_york", code: rules?.code ?? sampleCode(rules) }),
    checkStrategy: async ({ code = "" }) => {
      const line = code.split("\n").findIndex((text) => text.includes("oops")) + 1;
      return line ? { line, column: 1, message: "there is nothing called oops" } : null;
    },
    draftStrategy: async (wish, current) => ({
      rules: current?.code !== undefined || current?.pullback ? { ...noConditions, name: current.name, code: `// Changed for “${wish}”.\n${current.code ?? sampleCode(current)}` } : { ...structuredClone(current ?? breakout), name: current?.name ?? "Sample draft", stop_pct: 3 },
      notes: `Sample draft for “${wish}”. The 3% stop is made up.`,
    }),
    exportMql5: async (rules) => `/Downloads/${rules.name}.mq5`,
    rotation: async () => {
      const { symbols, hold } = settings.rotation;
      const held = symbols.slice(0, hold);
      const month = `${stamp(now).slice(0, 7)}-01`;
      const curve = candles.map((c, i) => ({ time: c.time, strategy_pct: i * 0.09, buy_hold_pct: (c.close / candles[0]!.close - 1) * 100, drawdown_pct: Math.max(0, 6 * Math.sin(i / 9)) }));
      const track: T.Track = {
        from: candles[0]!.time.slice(0, 10), total_pct: 14.3, yearly_pct: 10.8, worst_drop_pct: 6, hold_total_pct: 12.1, hold_yearly_pct: 9.4, hold_worst_drop_pct: 15.2,
        months: ["01", "02", "03"].map((m, i) => ({ month: `2026-${m}-01`, held: symbols.slice(i, i + hold), shares: hold, return_pct: i - 0.8 })), curve,
      };
      return {
        settings: structuredClone(settings.rotation), sample: settings.sample_data, month, held, shares: hold, recorded: settings.rotation.on ? stamp(now) : null,
        changes: [{ symbol: symbols.at(-1)!, move: "sell" }, ...held.map((symbol, i) => ({ symbol, move: i ? "keep" : "buy" }) as const)],
        ranks: symbols.map((symbol, i) => ({ symbol, score_pct: 12 - i * 2.4, rising: i < 5, held: i < hold })),
        ahead: held, last_candle: candles.at(-1)!.time, behind: [], backtest: track, result: { ...track, from: null, months: [], curve: [] },
      };
    },
    updateRotation: async () => ({ left: [], downloaded: 0, problems: [] }),
    onRotationRecorded: async () => () => {},
    scorecard: async (horizon) => ({
      card: { horizon, agreed: { count: 4, mean_pct: 1.2 }, disagreed: { count: 2, mean_pct: -0.3 } },
      conclusive: false,
      rows: [{ signal: signal("AAPL"), after_pct: 1.4 }],
    }),
    ask: async (_symbol, _timeframe, _history, question, onReply) => {
      const reply = `Sample answer to “${question}”. The **recent low** is marked.\n\n- Support: \`187\`\n- Resistance: \`240\`, from ~238 to ~241`;
      for (const space of reply.matchAll(/ /g)) {
        onReply(reply.slice(0, space.index));
        await new Promise((next) => setTimeout(next, 5));
      }
      return {
        reply,
        drawings: [{ label: "Recent low", kind: "level", price: Math.min(...candles.slice(-30).map((c) => c.low)) }],
        left_out: [],
      };
    },
    agenda: async () => ({
      windows: [event("Core CPI m/m", "USD", "high", 3), event("Retail Sales", "USD", "medium", 9), event("Building Permits", "USD", "low", 15)],
      blackout: null,
    }),
    sentiment: async (symbol) => {
      const read: T.Sentiment = {
        symbol,
        at: stamp(now),
        mood: "bullish",
        confidence: "low",
        summary: "Made-up reading of made-up news.",
        drivers: [{ headline: "Sample headline", url: "https://example.com/story", leaning: "bullish" }],
      };
      readings.set(symbol, read);
      return read;
    },
    lastSentiment: async (symbol) => readings.get(symbol) ?? null,
    nextRun: async () => (settings.auto_run ? stamp(now + DAY) : null),
    openLink: async () => {},
    onRunFinished: async () => () => {},
    aboutUpdates: async () => ({ version: "0.0.0", able: false, auto: true }),
    setAutoUpdate: async () => {},
    checkUpdate: async () => null,
    installUpdate: async () => {},
  };
}
