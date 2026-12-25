use super::indicators::{anchored_vwap, bollinger, ema, highest, lowest, opening_range, order_block, previous_day, rsi, sma};

/// Fills in one side of a condition and says from which bar it is ready. Kinds: 0 a number, 1 open, 2 high, 3 low,
/// 4 close, 5 simple average, 6 exponential average, 7 RSI, 8 highest high before, 9 lowest low before,
/// 10 and 11 the high and low of the first `period` minutes of the session, 12 and 13 those of the day before, 14 and 15 the
/// upper and lower Bollinger Bands, `number` standard deviations wide, 16 and 17 the volume-weighted average since the lowest
/// low and the highest high, 18 and 19 the top and bottom of the order block to buy from, 20 and 21 of the one to sell from.
pub fn operand(
    kind: i32,
    period: usize,
    number: f64,
    opens: &[f64],
    highs: &[f64],
    lows: &[f64],
    closes: &[f64],
    volumes: &[f64],
    session: &[i32],
    days: &[i32],
    out: &mut [f64],
) -> usize {
    let mut ready: usize = 0;
    if kind == 5 {
        sma(closes, period, out);
        ready = period - 1;
    } else if kind == 6 {
        ema(closes, period, out);
        ready = period - 1;
    } else if kind == 7 {
        rsi(closes, period, out);
        ready = period;
    } else if kind == 8 {
        highest(highs, period, out);
        ready = period;
    } else if kind == 9 {
        lowest(lows, period, out);
        ready = period;
    } else if kind == 10 {
        opening_range(highs, session, period, true, out);
    } else if kind == 11 {
        opening_range(lows, session, period, false, out);
    } else if kind == 12 {
        previous_day(highs, days, true, out);
    } else if kind == 13 {
        previous_day(lows, days, false, out);
    } else if kind == 14 {
        bollinger(closes, period, number, out);
        ready = period - 1;
    } else if kind == 15 {
        bollinger(closes, period, -number, out);
        ready = period - 1;
    } else if kind == 16 {
        anchored_vwap(highs, lows, closes, volumes, period, false, out);
        ready = period - 1;
    } else if kind == 17 {
        anchored_vwap(highs, lows, closes, volumes, period, true, out);
        ready = period - 1;
    } else if kind == 18 {
        order_block(opens, highs, lows, closes, period, true, true, out);
    } else if kind == 19 {
        order_block(opens, highs, lows, closes, period, true, false, out);
    } else if kind == 20 {
        order_block(opens, highs, lows, closes, period, false, true, out);
    } else if kind == 21 {
        order_block(opens, highs, lows, closes, period, false, false, out);
    } else {
        for i in 0..closes.len() {
            out[i] = number;
            if kind == 1 {
                out[i] = opens[i];
            } else if kind == 2 {
                out[i] = highs[i];
            } else if kind == 3 {
                out[i] = lows[i];
            } else if kind == 4 {
                out[i] = closes[i];
            }
        }
    }
    ready
}

/// Whether there is nothing to compare with: an opening range, a day before or an order block that isn't
/// there is zero.
pub fn missing(kind: i32, value: f64) -> bool {
    ((kind >= 10 && kind <= 13) || kind >= 18) && value == 0.0
}

/// The position to hold at each close: 1 long, 0 flat, -1 short.
///
/// Condition `c` belongs to `parts[c]`: 0 opens a long, 1 closes it, 2 opens a short, 3 closes it. All of the opening
/// ones have to hold, and any closing one is enough. Comparisons: 0 above, 1 below, 2 crosses above, 3 crosses below.
/// The stop and the target are in percent from the close that opened the position, judged at closes; 0 is none. After
/// either, the same side opens again only once its conditions have stopped holding.
///
/// `session`, `over` and `days` are those of `trading_day`. A `day_trade` opens one position a session at most, and holds none
/// where it is `over`.
pub fn rules(
    opens: &[f64],
    highs: &[f64],
    lows: &[f64],
    closes: &[f64],
    volumes: &[f64],
    parts: &[i32],
    left_kinds: &[i32],
    left_periods: &[usize],
    left_numbers: &[f64],
    comparisons: &[i32],
    right_kinds: &[i32],
    right_periods: &[usize],
    right_numbers: &[f64],
    stop_pct: f64,
    target_pct: f64,
    session: &[i32],
    over: &[bool],
    days: &[i32],
    day_trade: bool,
    can_short: bool,
    out: &mut [i32],
) {
    let len: usize = closes.len();
    let mut open_long: Vec<bool> = vec![false; len];
    let mut close_long: Vec<bool> = vec![false; len];
    let mut open_short: Vec<bool> = vec![false; len];
    let mut close_short: Vec<bool> = vec![false; len];
    for c in 0..parts.len() {
        // A side opens only if it has conditions to open on.
        for i in 0..len {
            if parts[c] == 0 {
                open_long[i] = true;
            } else if parts[c] == 2 {
                open_short[i] = true;
            }
        }
    }

    let mut left: Vec<f64> = vec![0.0; len];
    let mut right: Vec<f64> = vec![0.0; len];
    for c in 0..parts.len() {
        let left_ready: usize =
            operand(left_kinds[c], left_periods[c], left_numbers[c], opens, highs, lows, closes, volumes, session, days, &mut left);
        let right_ready: usize =
            operand(right_kinds[c], right_periods[c], right_numbers[c], opens, highs, lows, closes, volumes, session, days, &mut right);
        for i in 0..len {
            let mut holds: bool = false;
            let waits: bool = missing(left_kinds[c], left[i]) || missing(right_kinds[c], right[i]);
            if i >= left_ready && i >= right_ready && !waits {
                if comparisons[c] == 0 {
                    holds = left[i] > right[i];
                } else if comparisons[c] == 1 {
                    holds = left[i] < right[i];
                } else if i > left_ready
                    && i > right_ready
                    && !missing(left_kinds[c], left[i - 1])
                    && !missing(right_kinds[c], right[i - 1])
                {
                    if comparisons[c] == 2 {
                        holds = left[i] > right[i] && left[i - 1] <= right[i - 1];
                    } else {
                        holds = left[i] < right[i] && left[i - 1] >= right[i - 1];
                    }
                }
            }
            if parts[c] == 0 {
                open_long[i] = open_long[i] && holds;
            } else if parts[c] == 1 {
                close_long[i] = close_long[i] || holds;
            } else if parts[c] == 2 {
                open_short[i] = open_short[i] && holds;
            } else {
                close_short[i] = close_short[i] || holds;
            }
        }
    }

    let mut current: i32 = 0;
    let mut entry: f64 = 0.0;
    let mut stopped: i32 = 0;
    let mut opened: bool = false;
    for i in 0..len {
        if i == 0 || session[i] < 0 || session[i] <= session[i - 1] {
            opened = false;
        }
        let may_open: bool = !day_trade || (!over[i] && !opened);
        if (stopped == 1 && !open_long[i]) || (stopped == -1 && !open_short[i]) {
            stopped = 0;
        }
        if current != 0 {
            let gain_pct: f64 = (closes[i] / entry - 1.0) * 100.0 * current as f64;
            if (stop_pct > 0.0 && gain_pct <= -stop_pct) || (target_pct > 0.0 && gain_pct >= target_pct) {
                stopped = current;
                current = 0;
            } else if (day_trade && over[i]) || (current == 1 && close_long[i]) || (current == -1 && close_short[i]) {
                current = 0;
            }
        }
        let buys: bool = may_open && open_long[i] && !close_long[i] && stopped != 1;
        let sells: bool = may_open && can_short && open_short[i] && !close_short[i] && stopped != -1;
        // Both at once say nothing.
        if buys && !sells && current != 1 {
            current = 1;
            opened = true;
            entry = closes[i];
        } else if sells && !buys && current != -1 {
            current = -1;
            opened = true;
            entry = closes[i];
        }
        out[i] = current;
    }
}
