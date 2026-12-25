# Domain model

Signal Desk watches instruments and says when to buy or sell. **It never places an order.** Code does the maths;
Claude gives its judgement and can only hold a new position back.

## Words

| Word | Meaning |
|---|---|
| Instrument | A symbol, its class (stock, forex, commodity), what trading it costs and whether it may go short. Until the user says, stocks may not and the rest may. |
| Candle | Open, high, low, close and volume of one bar, by its UTC opening time. |
| Timeframe | How long a bar lasts: 1m, 5m, 15m, 30m, 1h, 4h, 1D, 1W. |
| Series | Candles in time order, each time once. Only closed ones reach the rule. |
| Strategy | What decides the stance: the built-in rule, or conditions or code of the user's own. Each instrument follows one. |
| Code | A strategy as a script that gives the stance at each close. Every strategy can be written out as one that decides the same. |
| Fault | What is wrong with code, and on which line. A strategy with one makes no signal. |
| Condition | A comparison of two prices or indicators at a candle's close. |
| Session | A stock exchange's day by its published calendar: New York's, 09:30 to 16:00 or 13:00, or London's, 08:00 to 16:30 or 12:30. |
| Day before | The last whole day of trading. A day ends at 17:00 in New York, for every instrument. |
| Anchored VWAP | The average price, weighed by volume, since the lowest low or highest high of so many candles. Without volume each candle counts the same. |
| Order block | The last opposite candle before a close beyond the candles before it. It counts from the next candle until a close through it. |
| VWAP pullback | A strategy that buys dips to the day's VWAP in an uptrend, or the mirror of it. It has settings instead of conditions. |
| Draft | A strategy Claude wrote from the user's words. Nothing follows it until the user saves it and says so. |
| Stance | Long, flat or short. Short only where the instrument may go short. |
| Action | What to do to move between stances: buy, sell or hold. |
| Signal | The rule's answer for one closed bar, with Claude's review if it was asked. |
| Review | Claude agrees or disagrees, with confidence, risks and what would prove it wrong. |
| Veto | A review that disagrees with opening a position. Nothing is opened. |
| Blackout | The time around scheduled news when no new position is opened. |
| Sentiment | Claude's reading of public news about an instrument, with links. |
| Journal | Every signal made going forward. It is only added to. |
| Scorecard | How journalled signals did, split by whether Claude agreed. |
| Drawing | A level, line, zone or marker that Claude puts on the chart. |

## Rules

1. A strategy makes every signal. The built-in one is a fast and slow moving average with an RSI filter. Claude can
   draft a strategy, but can't create a signal.
2. Claude and the news calendar can hold back a new position. Neither can block an exit.
3. A candle that is still forming is never used.
4. Backtests fill at the next bar's open and include costs. They leave out Claude and past blackouts.
5. The scorecard judges only journalled signals. Nothing is backfilled.
6. Sample data is never journalled.
7. Code sees closed candles up to the one it decides, and nothing else: no files, no network, no clock. See
   `strategy-code.md`.
8. If the calendar can't be read and the news guard is on, new positions wait.

## Layers

`domain` holds the above and does no input or output. `application` holds the use cases and the ports they need.
`infrastructure` implements the ports (files, Twelve Data, Claude, the script engine, Forex Factory's calendar, the keychain).
`src-tauri/src` and `cli` only call the application. In the interface, only `src/lib/tauri.ts` knows of Tauri.
Tests in both languages fail if a layer reaches the wrong way.

## MetaTrader

A strategy can be exported as an MQL5 indicator with arrows and alerts. It places no trades. Its rules run in code that is
translated from `domain/src/portable`, which the backtest runs too, so neither can be changed without the other.
Strategies written in code can't be exported yet.
