# Strategy code

A strategy is one function, `candle`. It runs at the close of every candle, from the oldest to the newest, and ends with the position to hold: `LONG`, `FLAT` or `SHORT`. The position is opened or closed at the next candle's open.

```rust
// Buys strength in an uptrend.
// Gets out under the 50-bar average, or 3% under the entry.
const STOP = 3.0;

fn candle() {
    if position == LONG {
        let gain = (close / entry - 1.0) * 100.0;
        if close < sma(50) || gain <= -STOP { return FLAT; }
        return LONG;
    }
    if close > highest_high(20) && close > sma(200) { return LONG; }
    FLAT
}
```

The comment at the top describes the strategy in the rest of the app. Constants at the top are its settings.

## Remembering things

`start` gives what to remember from one candle to the next. In `candle` it is `this`.

```rust
fn start() { #{ losses: 0 } }

fn candle() {
    if new_day { this.losses = 0; }
    // …
    FLAT
}
```

Other functions don't see `this`: hand them what they need. `return` leaves a function early, and its last line without a `;` is its result.

## The candle

| Name | What it is |
| --- | --- |
| `open` `high` `low` `close` `volume` | This candle's. `close(1)` is the close before, `close(2)` the one before that |
| `bar_index` | 0 for the first candle |
| `bar_minutes` | The length of a candle |
| `new_day` | The first candle of a day. Days change at 17:00 in New York |
| `new_session` | The first candle of the session |
| `session_minutes` | Minutes since the session opened, or -1 outside it |
| `session_over` | Too late in the session to hold a position |

## The position

| Name | What it is |
| --- | --- |
| `position` | What is held now: `LONG`, `FLAT` or `SHORT` |
| `entry` | The price it was opened at |
| `entry_close` | The close that decided it |
| `bars_held` | Candles since then |
| `can_short` | Whether this instrument may go short. If not, `SHORT` counts as `FLAT` |

## Indicators

Each takes one more number to look back: `sma(50, 1)` is the average one candle ago.

| Name | What it is |
| --- | --- |
| `sma(n)` `ema(n)` `rsi(n)` | Of the last `n` closes |
| `highest_high(n)` `lowest_low(n)` | Of the `n` candles before this one |
| `bollinger_upper(n, w)` `bollinger_lower(n, w)` | `w` standard deviations from the average |
| `opening_high(m)` `opening_low(m)` | Of the first `m` minutes of the session, once they are over |
| `previous_high()` `previous_low()` | Of the whole day before |
| `vwap_from_low(n)` `vwap_from_high(n)` | VWAP since the lowest low or highest high of `n` candles |
| `buy_block_top(n)` `buy_block_bottom(n)` | The latest order block to buy from |
| `sell_block_top(n)` `sell_block_bottom(n)` | The latest order block to sell from |

An indicator that isn't ready yet is missing. No comparison with a missing value holds, and `is_missing(x)` tells.

## Also

- `plot("Name", value)` draws a line on the chart, 8 at most.
- `abs(x)` `max(a, b)` `min(a, b)` `x.sqrt()` `x.floor()` `x.round()`
- Lists: `this.seen.push(close)`, `this.seen.len()`, `this.seen[0]`, `this.seen.remove(0)`. Loops: `for x in list { }`, `for i in 0..10 { }`.
- Whole numbers divide to whole numbers: `7 / 2` is 3, `7 / 2.0` is 3.5.
- Code sees closed candles up to this one, and nothing else: no files, no network, no other instruments.
