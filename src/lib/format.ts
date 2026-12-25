// Numbers and times as the screens show them.

import type { Rules, Signal, Timeframe } from "./types";

/** A time from the program, which is UTC without saying so. */
export const utc = (time: string): Date => new Date(`${time}Z`);

/** `like` sets the decimals where the figure is a distance, such as ATR, and not a price. */
export const price = (value: number | null | undefined, like: number | null | undefined = value): string =>
  value == null ? "–" : value.toFixed(Math.abs(like ?? value) < 10 ? 5 : 2);

export const percent = (value: number | null | undefined, digits = 1): string =>
  value == null ? "–" : `${value > 0 ? "+" : ""}${value.toFixed(digits)}%`;

export const day = (time: string): string => utc(time).toLocaleDateString("en-GB", { day: "2-digit", month: "short" });

export const clock = (time: string): string => utc(time).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

export const moment = (time: string): string => `${day(time)} ${clock(time)}`;

/** The one word for what a signal says to do. */
export function headline(signal: Signal): string {
  if (signal.held_for) return "WAIT";
  if (signal.vetoed && signal.action === "HOLD") return "VETOED";
  return signal.action;
}

const SHAPES: Record<string, string> = { BUY: "▲", SELL: "▼", HOLD: "■", WAIT: "■", VETOED: "■" };

/** Never colour alone: the word comes with its shape. */
export const badge = (word: string): string => `${SHAPES[word] ?? "■"} ${word}`;

export const isoDay = (time: string): string => utc(time).toLocaleDateString("en-CA");

const TIMEFRAMES: Record<Timeframe, { name: string; minutes: number }> = {
  "1min": { name: "1m", minutes: 1 },
  "5min": { name: "5m", minutes: 5 },
  "15min": { name: "15m", minutes: 15 },
  "30min": { name: "30m", minutes: 30 },
  "1h": { name: "1H", minutes: 60 },
  "4h": { name: "4H", minutes: 240 },
  "1day": { name: "1D", minutes: 1440 },
  "1week": { name: "1W", minutes: 10080 },
};

export const timeframes = Object.keys(TIMEFRAMES) as Timeframe[];

export const timeframeName = (timeframe: Timeframe): string => TIMEFRAMES[timeframe].name;

export const minutesOf = (timeframe: Timeframe): number => TIMEFRAMES[timeframe].minutes;

/** A line through the values, as an SVG path in a `width` by `height` box. */
export function sparkline(values: number[], width: number, height: number): string {
  if (values.length < 2) return "";
  const low = Math.min(...values);
  const span = Math.max(...values) - low || 1;
  return values
    .map((v, i) => `${i ? "L" : "M"}${((i / (values.length - 1)) * width).toFixed(1)} ${(height - ((v - low) / span) * height).toFixed(1)}`)
    .join("");
}

/** Whether a strategy needs candles of at most half an hour. */
export const withinTheDay = (rules: Rules | null) => !!rules && (rules.day_trade || !!rules.pullback || /\b(session_|new_session|new_day|opening_)/.test(rules.code ?? ""));
