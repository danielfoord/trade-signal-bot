// Everything the page asks of the program. `tauri.ts` is the real one and `fake.ts` stands in for tests and a browser.

import type * as T from "./types";

export interface Api {
  settings(): Promise<T.Settings>;
  saveSettings(settings: T.Settings): Promise<void>;
  secretsSet(): Promise<[T.Secret, boolean][]>;
  setSecret(secret: T.Secret, value: string): Promise<void>;
  signedIn(): Promise<boolean>;
  signIn(onStep: (step: T.SignInStep) => void): Promise<void>;
  signOut(): Promise<void>;
  /** For the whole watchlist, on candles of this length. */
  fetchAndAnalyse(timeframe: T.Timeframe): Promise<T.Run>;
  watchlist(): Promise<T.WatchRow[]>;
  chart(symbol: string, timeframe: T.Timeframe): Promise<T.ChartView>;
  /** `rules` is the strategy to test; without one it is the built-in rule. Candles it lacks are downloaded. */
  backtest(symbol: string, timeframe: T.Timeframe, last: number | null, rules: T.Rules | null): Promise<T.Backtest>;
  /** Ready-made strategies to start from. */
  presets(): Promise<T.Rules[]>;
  /** The same strategy written out as code. Without one it is the built-in rule. */
  strategyCode(rules: T.Rules | null): Promise<T.Rules>;
  /** What is wrong with a strategy's code, if anything. */
  checkStrategy(rules: T.Rules): Promise<T.Fault | null>;
  /** Claude turns words into a strategy, or changes the `current` one. Nothing is saved. */
  draftStrategy(wish: string, current: T.Rules | null): Promise<T.Draft>;
  /** Writes an indicator for MetaTrader 5 and gives the file. */
  exportMql5(rules: T.Rules): Promise<string>;
  rotation(): Promise<T.Rotation>;
  /** Downloads the funds' candles that are behind, and puts the month on record if rotation is on. */
  updateRotation(): Promise<T.RotationUpdate>;
  /** After the schedule has put a month on record. */
  onRotationRecorded(then: () => void): Promise<() => void>;
  scorecard(horizon: number): Promise<T.Scorecard>;
  /** `onReply` gets the reply so far each time there is more of it. */
  ask(symbol: string, timeframe: T.Timeframe, history: T.ChatTurn[], question: string, onReply: (reply: string) => void): Promise<T.ChatAnswer>;
  agenda(symbol: string): Promise<T.Agenda>;
  sentiment(symbol: string, again: boolean): Promise<T.Sentiment>;
  lastSentiment(symbol: string): Promise<T.Sentiment | null>;
  nextRun(): Promise<string | null>;
  openLink(url: string): Promise<void>;
  /** After a scheduled run, with what went wrong in it. */
  onRunFinished(then: (problems: T.Run["problems"]) => void): Promise<() => void>;
  aboutUpdates(): Promise<T.About>;
  setAutoUpdate(auto: boolean): Promise<void>;
  checkUpdate(asked: boolean): Promise<T.Update | null>;
  installUpdate(progress: (percent: number | null) => void): Promise<void>;
}
