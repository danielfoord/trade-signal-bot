// The shapes the Rust commands send. Times are UTC without a zone, as "2026-01-31T14:30:00".

export type Timeframe = "1min" | "5min" | "15min" | "30min" | "1h" | "4h" | "1day" | "1week";
export type AssetClass = "stock" | "forex" | "commodity";
export type Action = "BUY" | "SELL" | "HOLD";
export type Stance = "long" | "flat" | "short";
export type Level = "low" | "medium" | "high";
export type Impact = "high" | "medium" | "low" | "holiday";
export type Mood = "bullish" | "neutral" | "bearish";
export type Secret = "twelve_data_key" | "webhook_url";

export interface Instrument {
  symbol: string;
  class: AssetClass;
  cost_bps: number;
  financing_bps: number;
  /** Whether it may go short. Without a say, stocks may not and the rest may. */
  short?: boolean | null;
  /** The name of the user's strategy it follows. Without one it is the built-in rule. */
  strategy?: string | null;
}

export type OperandKind = "number" | "open" | "high" | "low" | "close" | "sma" | "ema" | "rsi" | "highest_high" | "lowest_low" | "opening_high" | "opening_low" | "previous_high" | "previous_low" | "bollinger_upper" | "bollinger_lower" | "vwap_from_low" | "vwap_from_high" | "buy_block_top" | "buy_block_bottom" | "sell_block_top" | "sell_block_bottom";
/** `value` goes with a number and with the bands, in standard deviations, and `period` with those that look at several bars, or minutes for the opening ones. */
export interface Operand {
  kind: OperandKind;
  period?: number;
  value?: number;
}
export type Comparison = "above" | "below" | "crosses_above" | "crosses_below";
export interface Condition {
  left: Operand;
  is: Comparison;
  right: Operand;
}
export type Part = "open_long" | "close_long" | "open_short" | "close_short";

/** A strategy of the user's own. */
export type Rules = Record<Part, Condition[]> & {
  name: string;
  /** In percent; zero is none. */
  stop_pct: number;
  target_pct: number;
  /** One position a day at most, inside the session. */
  day_trade: boolean;
  session: "new_york" | "london";
  /** Decides in place of the conditions, the stop and the target. */
  pullback?: Pullback;
  /** Decides in place of all the above, except the name and the session. */
  code?: string;
};

/** The settings of a pullback to the day's VWAP. The target is in times the risk. */
export interface Pullback {
  sides: "both" | "long" | "short";
  bias: "off" | "block" | "require";
  target_r: number;
}

/** What is wrong with a strategy's code. The line counts from 1, or is 0 if the fault has no place. */
export interface Fault {
  line: number;
  column: number;
  message: string;
}

export interface Draft {
  rules: Rules;
  notes: string;
}

export interface RotationSettings {
  on: boolean;
  hold: number;
  cost_bps: number;
  /** The first is also what it is compared with. */
  symbols: string[];
}

/** How the rotation went, against holding its first fund. */
export interface Track {
  from: string | null;
  total_pct: number;
  yearly_pct: number;
  worst_drop_pct: number;
  hold_total_pct: number;
  hold_yearly_pct: number;
  hold_worst_drop_pct: number;
  months: { month: string; held: string[]; shares: number; return_pct: number }[];
  curve: Backtest["curve"];
}

export interface Rotation {
  settings: RotationSettings;
  sample: boolean;
  month: string;
  /** Null while candles from before the month are missing. */
  held: string[] | null;
  shares: number;
  recorded: string | null;
  changes: { symbol: string; move: "buy" | "keep" | "sell" }[];
  ranks: { symbol: string; score_pct: number | null; rising: boolean; held: boolean }[];
  /** What it would hold if a month began now. */
  ahead: string[];
  last_candle: string | null;
  /** Funds with candles missing. */
  behind: string[];
  backtest: Track;
  /** What came of the record. */
  result: Track;
}

export interface RotationUpdate {
  left: string[];
  downloaded: number;
  problems: Run["problems"];
}

export interface Settings {
  model: string;
  timeframe: Timeframe;
  history: number;
  auto_run: boolean;
  notify: boolean;
  sample_data: boolean;
  news_guard: { enabled: boolean; minutes_before: number; minutes_after: number; impacts: Impact[] };
  news_in_review: boolean;
  strategy: { fast: number; slow: number; rsi_period: number; rsi_max_long: number; rsi_min_short: number };
  rotation: RotationSettings;
  strategies: Rules[];
  instruments: Instrument[];
}

export interface Review {
  verdict: "agree" | "disagree";
  confidence: Level;
  rationale: string;
  invalidation: string;
  risks: string[];
}

export interface Signal {
  symbol: string;
  timeframe: Timeframe;
  time: string;
  close: number;
  previous: Stance;
  stance: Stance;
  action: Action;
  vetoed: boolean;
  held_for: string | null;
  review: Review | null;
}

export interface Candle {
  time: string;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
}

export interface Stats {
  bars: number;
  total_return_pct: number;
  cagr_pct: number;
  buy_hold_pct: number;
  max_drawdown_pct: number;
  sharpe: number;
  sortino: number;
  trades: number;
  win_rate_pct: number;
  profit_factor: number | null;
  time_in_market_pct: number;
}

export interface Trade {
  side: Stance;
  entry_time: string;
  entry_price: number;
  exit_time: string;
  exit_price: number;
  bars: number;
  return_pct: number;
  open: boolean;
}

export interface Backtest {
  /** The strategy that was tested, and what it does in words. */
  strategy: string;
  rule: string[];
  caveat: string | null;
  stats: Stats;
  trades: Trade[];
  curve: { time: string; strategy_pct: number; buy_hold_pct: number; drawdown_pct: number }[];
}

export interface Mark {
  time: string;
  action: Action;
  close: number;
  rsi: number | null;
  after_pct: number | null;
}

export interface ChartView {
  symbol: string;
  timeframe: Timeframe;
  candles: Candle[];
  /** The strategy the instrument follows, and what it does in words. */
  strategy: string;
  rule: string[];
  /** Why the strategy can't decide on this chart, if it can't. */
  unfit: string | null;
  /** What to know about the strategy's figures on these candles. */
  caveat: string | null;
  lines: { name: string; values: (number | null)[] }[];
  rsi_period: number;
  rsi: (number | null)[];
  atr: number | null;
  marks: Mark[];
  signal: Signal | null;
  backtest: Stats;
  sample: boolean;
}

export interface WatchRow {
  symbol: string;
  class: AssetClass;
  price: number | null;
  change_pct: number | null;
  recent: number[];
  action: Action | null;
  vetoed: boolean;
}

export type Drawing = { label: string } & (
  | { kind: "level"; price: number }
  | { kind: "zone"; low: number; high: number }
  | { kind: "trendline"; from: string; from_price: number; to: string; to_price: number }
  | { kind: "marker"; at: string; price: number }
);

export interface ChatTurn {
  question: string;
  reply: string;
}

export interface ChatAnswer {
  reply: string;
  drawings: Drawing[];
  left_out: string[];
}

export interface Window {
  from: string;
  to: string;
  blocks: boolean;
  event: { title: string; currency: string; impact: Impact; time: string };
}

export interface Agenda {
  windows: Window[];
  blackout: { reason: string; until: string | null } | null;
}

export interface Sentiment {
  symbol: string;
  at: string;
  mood: Mood;
  confidence: Level;
  summary: string;
  drivers: { headline: string; url: string; leaning: Mood }[];
}

export interface Run {
  report: unknown[];
  problems: { about: string; message: string }[];
}

export interface Scorecard {
  card: { horizon: number; agreed: { count: number; mean_pct: number }; disagreed: { count: number; mean_pct: number } };
  conclusive: boolean;
  rows: { signal: Signal; after_pct: number | null }[];
}

export interface About {
  version: string;
  able: boolean;
  auto: boolean;
}

export interface Update {
  version: string;
  notes: string;
}

/** How far a sign-in is. The tool is only downloaded the first time; the number is in percent, if the size is known. */
export type SignInStep = "in_browser" | { downloading: number | null };
