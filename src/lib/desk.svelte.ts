// What the window is showing, and the actions that change it.

import type { Api } from "./api";
import { minutesOf } from "./format";
import type * as T from "./types";

export type Screen = "terminal" | "strategies" | "rotation" | "backtest" | "scorecard" | "settings";
export type Tab = "signal" | "news" | "chat";
export interface Turn extends T.ChatTurn {
  /** What the answer added to the chart. */
  added: string;
}
export interface Drawn {
  drawing: T.Drawing;
  shown: boolean;
}

/** A strategy being written. It stays while other screens are looked at. */
export interface Editing {
  rules: T.Rules;
  /** The name it was saved under, or empty for a new one. */
  saved: string;
  /** What Claude said about it. */
  notes: string;
}

export class Desk {
  editing = $state<Editing | null>(null);
  /** Strategies the app comes with. */
  presets = $state.raw<T.Rules[]>([]);
  /** Those the user hasn't saved under the same name. */
  readonly readyMade = $derived(this.presets.filter((p) => !this.settings?.strategies.some((s) => s.name === p.name)));
  screen = $state<Screen>("terminal");
  tab = $state<Tab>("signal");
  settings = $state<T.Settings | null>(null);
  rows = $state<T.WatchRow[]>([]);
  symbol = $state("");
  timeframe = $state<T.Timeframe>("1day");
  chart = $state.raw<T.ChartView | null>(null);
  agenda = $state.raw<T.Agenda | null>(null);
  sentiment = $state.raw<T.Sentiment | null>(null);
  turns = $state<Turn[]>([]);
  /** The question being answered, with the reply so far. */
  asking = $state<T.ChatTurn | null>(null);
  drawings = $state<Drawn[]>([]);
  problems = $state<string[]>([]);
  nextRun = $state<string | null>(null);
  busy = $state("");

  /** Counts choices of chart, so that a slow answer for an old one is dropped. */
  private choice = 0;

  constructor(readonly api: Api) {}

  /** Runs something slow, saying what, and keeps what goes wrong. */
  async attempt(what: string, job: () => Promise<void>): Promise<void> {
    this.busy = what;
    this.problems = [];
    try {
      await job();
    } catch (e) {
      this.problems = [String(e)];
    } finally {
      this.busy = "";
    }
  }

  async start(): Promise<void> {
    await this.attempt("Loading", async () => {
      this.presets = await this.api.presets();
      await this.reload();
    });
  }

  /** By its name, saved or ready-made. None is the built-in rule. */
  strategy(name: string | null): T.Rules | null {
    return [...(this.settings?.strategies ?? []), ...this.presets].find((s) => s.name === name) ?? null;
  }

  /** Reads the settings, the watchlist and the chart again. The chart stays as it is, unless the timeframe in Settings changed. */
  async reload(): Promise<void> {
    const settings = await this.api.settings();
    const changed = settings.timeframe !== this.settings?.timeframe;
    this.settings = settings;
    this.rows = await this.api.watchlist();
    this.nextRun = await this.api.nextRun();
    const listed = this.rows.some((r) => r.symbol === this.symbol);
    await this.show(listed ? this.symbol : (this.rows[0]?.symbol ?? ""), changed ? settings.timeframe : this.timeframe);
  }

  async show(symbol: string, timeframe: T.Timeframe): Promise<void> {
    const choice = ++this.choice;
    if (symbol !== this.symbol || timeframe !== this.timeframe) {
      // What was said and drawn belongs to the chart it was about.
      this.turns = [];
      this.asking = null;
      this.drawings = [];
    }
    this.symbol = symbol;
    this.timeframe = timeframe;
    this.chart = null;
    this.agenda = null;
    this.sentiment = null;
    if (!symbol) return;
    try {
      const [agenda, sentiment] = await Promise.all([this.api.agenda(symbol), this.api.lastSentiment(symbol)]);
      if (choice !== this.choice) return;
      this.agenda = agenda;
      this.sentiment = sentiment;
      const chart = await this.api.chart(symbol, timeframe);
      if (choice !== this.choice) return;
      this.chart = chart;
      this.problems = [];
    } catch (e) {
      if (choice === this.choice) this.problems = [String(e)];
    }
  }

  async fetchAndAnalyse(): Promise<void> {
    await this.attempt("Fetching and analysing", async () => {
      const run = await this.api.fetchAndAnalyse(this.timeframe);
      await this.reload();
      this.report(run.problems);
    });
  }

  /** Shows what a scheduled run found, and what went wrong in it. */
  async runFinished(problems: T.Run["problems"]): Promise<void> {
    await this.attempt("Loading", async () => {
      await this.reload();
      this.report(problems);
    });
  }

  /** Changes the settings and shows what follows from it. */
  private async change(edit: (settings: T.Settings) => void): Promise<void> {
    const settings = await this.api.settings();
    edit(settings);
    await this.api.saveSettings(settings);
    await this.reload();
  }

  /** Has an instrument follow a strategy, or the built-in rule. A ready-made one becomes one of the user's. */
  async follow(symbol: string, strategy: string | null): Promise<void> {
    await this.attempt("Changing the strategy", () =>
      this.change((settings) => {
        const readyMade = this.readyMade.find((p) => p.name === strategy);
        if (readyMade) settings.strategies.push(readyMade);
        for (const i of settings.instruments) if (i.symbol === symbol) i.strategy = strategy;
      }),
    );
  }

  /** Whether it was saved. Instruments that follow it go on doing so under a new name. */
  async saveStrategy(rules: T.Rules, was: string): Promise<boolean> {
    let done = false;
    await this.attempt("Saving the strategy", async () => {
      await this.change((settings) => {
        const at = settings.strategies.findIndex((s) => s.name === was);
        if (was && at >= 0) settings.strategies[at] = rules;
        else settings.strategies.push(rules);
        for (const i of settings.instruments) if (was && i.strategy === was) i.strategy = rules.name;
      });
      done = true;
    });
    return done;
  }

  /** Those that followed it go back to the built-in rule. */
  async deleteStrategy(name: string): Promise<void> {
    await this.attempt("Deleting the strategy", async () => {
      await this.change((settings) => {
        settings.strategies = settings.strategies.filter((s) => s.name !== name);
        for (const i of settings.instruments) if (i.strategy === name) i.strategy = null;
      });
      this.editing = null;
    });
  }

  /** Adds to what loading the screen already complained of. */
  private report(problems: T.Run["problems"]): void {
    this.problems = [...new Set([...this.problems, ...problems.map((p) => `${p.about}: ${p.message}`)])];
  }

  async openLink(url: string): Promise<void> {
    try {
      await this.api.openLink(url);
    } catch (e) {
      this.problems = [`The link didn't open: ${String(e)}`];
    }
  }

  async readNews(again: boolean): Promise<void> {
    const symbol = this.symbol;
    await this.attempt("Reading the news", async () => {
      const read = await this.api.sentiment(symbol, again);
      if (symbol === this.symbol) this.sentiment = read;
    });
  }

  /** Whether there was an answer. */
  async ask(question: string): Promise<boolean> {
    const text = question.trim();
    if (!text || this.busy) return false;
    const choice = this.choice;
    let answered = false;
    await this.attempt("Claude is looking at the chart", async () => {
      const history = this.turns.map(({ question, reply }) => ({ question, reply }));
      this.asking = { question: text, reply: "" };
      const answer = await this.api.ask(this.symbol, this.timeframe, history, text, (reply) => {
        if (choice === this.choice && this.asking) this.asking.reply = reply;
      }).finally(() => (this.asking = null));
      answered = true;
      if (choice !== this.choice) return;
      const reply = answer.left_out.length ? `${answer.reply}\n\nNot drawn: ${answer.left_out.join("; ")}` : answer.reply;
      const count = answer.drawings.length;
      this.turns.push({ question: text, reply, added: count ? `+ ${count} ${count === 1 ? "drawing" : "drawings"}` : "" });
      this.drawings.push(...answer.drawings.map((drawing) => ({ drawing, shown: true })));
    });
    return answered;
  }
}
