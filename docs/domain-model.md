# Domain model

Signal Desk watches instruments and says when to buy or sell. **It never places an order.** Code does the maths;
Claude gives its judgement and can only hold a new position back.

## Words

| Word | Meaning |
|---|---|
| Instrument | A symbol, its class (stock, forex, commodity) and what trading it costs. |
| Candle | Open, high, low, close and volume of one bar, by its UTC opening time. |
| Timeframe | How long a bar lasts: 15m, 1h, 4h, 1D, 1W. |
| Series | Candles in time order, each time once. Only closed ones reach the rule. |
| Stance | Long, flat or short. Stocks are never short. |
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

1. The rule is a fast and slow moving average with an RSI filter. Claude can't create a signal.
2. Claude and the news calendar can hold back a new position. Neither can block an exit.
3. A candle that is still forming is never used.
4. Backtests fill at the next bar's open and include costs. They leave out Claude and past blackouts.
5. The scorecard judges only journalled signals. Nothing is backfilled.
6. Sample data is never journalled.
7. If the calendar can't be read and the news guard is on, new positions wait.

## Layers

`domain` holds the above and does no input or output. `application` holds the use cases and the ports they need.
`infrastructure` implements the ports (files, Twelve Data, Claude, Forex Factory's calendar, the keychain).
`src-tauri/src` and `cli` only call the application. In the interface, only `src/lib/tauri.ts` knows of Tauri.
Tests in both languages fail if a layer reaches the wrong way.
