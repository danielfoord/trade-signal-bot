//! Each output is as long as its input. Bars before an indicator is ready hold zero.

/// Ready from bar `n - 1`.
pub fn sma(values: &[f64], n: usize, out: &mut [f64]) {
    for i in 0..values.len() {
        out[i] = 0.0;
        if n > 0 && i + 1 >= n {
            let mut sum: f64 = 0.0;
            for j in (i + 1 - n)..=i {
                sum += values[j];
            }
            out[i] = sum / n as f64;
        }
    }
}

/// Wilder's smoothing, seeded with a simple average. Ready from bar `n`.
pub fn rsi(closes: &[f64], n: usize, out: &mut [f64]) {
    for i in 0..closes.len() {
        out[i] = 0.0;
    }
    if n == 0 || closes.len() <= n {
        return;
    }
    let mut gain: f64 = 0.0;
    let mut loss: f64 = 0.0;
    for i in 1..closes.len() {
        let up: f64 = (closes[i] - closes[i - 1]).max(0.0);
        let down: f64 = (closes[i - 1] - closes[i]).max(0.0);
        if i <= n {
            gain += up;
            loss += down;
            if i == n {
                gain /= n as f64;
                loss /= n as f64;
            }
        } else {
            gain = (gain * (n - 1) as f64 + up) / n as f64;
            loss = (loss * (n - 1) as f64 + down) / n as f64;
        }
        if i >= n {
            out[i] = if gain + loss == 0.0 { 50.0 } else { 100.0 * gain / (gain + loss) };
        }
    }
}

/// Seeded with a simple average. Ready from bar `n - 1`.
pub fn ema(values: &[f64], n: usize, out: &mut [f64]) {
    let mut average: f64 = 0.0;
    for i in 0..values.len() {
        out[i] = 0.0;
        if n > 0 {
            if i < n {
                average += values[i] / n as f64;
            } else {
                average += (values[i] - average) * 2.0 / (n + 1) as f64;
            }
            if i + 1 >= n {
                out[i] = average;
            }
        }
    }
}

/// The highest of the `n` bars before this one, so that a bar can break it. Ready from bar `n`.
pub fn highest(values: &[f64], n: usize, out: &mut [f64]) {
    for i in 0..values.len() {
        out[i] = 0.0;
        if n > 0 && i >= n {
            let mut most: f64 = values[i - n];
            for j in (i - n)..i {
                most = most.max(values[j]);
            }
            out[i] = most;
        }
    }
}

/// The lowest of the `n` bars before this one. Ready from bar `n`.
pub fn lowest(values: &[f64], n: usize, out: &mut [f64]) {
    for i in 0..values.len() {
        out[i] = 0.0;
        if n > 0 && i >= n {
            let mut least: f64 = values[i - n];
            for j in (i - n)..i {
                least = least.min(values[j]);
            }
            out[i] = least;
        }
    }
}

/// The highest (`upper`) or lowest price of the first `minutes` of each session, from the bar after them to the session's
/// end. `session` has the minutes from the session's start to each bar's, or -1 outside. Zero where there is none, as when
/// the first bar is missing.
pub fn opening_range(values: &[f64], session: &[i32], minutes: usize, upper: bool, out: &mut [f64]) {
    let mut reached: f64 = 0.0;
    for i in 0..values.len() {
        out[i] = 0.0;
        if session[i] == 0 {
            reached = values[i];
        } else if session[i] < 0 || (i > 0 && session[i] < session[i - 1]) {
            reached = 0.0;
        } else if session[i] < minutes as i32 {
            if reached > 0.0 {
                reached = if upper { reached.max(values[i]) } else { reached.min(values[i]) };
            }
        } else {
            out[i] = reached;
        }
    }
}

/// The highest (`upper`) or lowest price of the day before, by the numbers in `days`. Zero until a whole day has been seen:
/// the first one may have started before the first bar.
pub fn previous_day(values: &[f64], days: &[i32], upper: bool, out: &mut [f64]) {
    let mut level: f64 = 0.0;
    let mut reached: f64 = 0.0;
    let mut whole: bool = false;
    for i in 0..values.len() {
        if i > 0 && days[i] != days[i - 1] {
            level = if whole { reached } else { 0.0 };
            whole = true;
            reached = values[i];
        } else if i == 0 {
            reached = values[i];
        } else {
            reached = if upper { reached.max(values[i]) } else { reached.min(values[i]) };
        }
        out[i] = level;
    }
}

/// A Bollinger Band: the simple average and `width` standard deviations of the same bars, less than zero for the lower
/// band. Ready from bar `n - 1`.
pub fn bollinger(values: &[f64], n: usize, width: f64, out: &mut [f64]) {
    for i in 0..values.len() {
        out[i] = 0.0;
        if n > 0 && i + 1 >= n {
            let mut sum: f64 = 0.0;
            for j in (i + 1 - n)..=i {
                sum += values[j];
            }
            let mean: f64 = sum / n as f64;
            let mut squares: f64 = 0.0;
            for k in (i + 1 - n)..=i {
                squares += (values[k] - mean) * (values[k] - mean);
            }
            out[i] = mean + width * (squares / n as f64).sqrt();
        }
    }
}

/// The average price, weighed by volume, since the highest (`upper`) or lowest price of the last `n` bars, this one
/// included. Bars without any volume since then count the same. Ready from bar `n - 1`.
pub fn anchored_vwap(highs: &[f64], lows: &[f64], closes: &[f64], volumes: &[f64], n: usize, upper: bool, out: &mut [f64]) {
    for i in 0..closes.len() {
        out[i] = 0.0;
        if n > 0 && i + 1 >= n {
            let mut anchor: usize = i + 1 - n;
            for j in (i + 1 - n)..=i {
                if (upper && highs[j] >= highs[anchor]) || (!upper && lows[j] <= lows[anchor]) {
                    anchor = j;
                }
            }
            let mut money: f64 = 0.0;
            let mut volume: f64 = 0.0;
            let mut plain: f64 = 0.0;
            for k in anchor..=i {
                let price: f64 = (highs[k] + lows[k] + closes[k]) / 3.0;
                money += price * volumes[k];
                volume += volumes[k];
                plain += price;
            }
            out[i] = if volume > 0.0 { money / volume } else { plain / (i + 1 - anchor) as f64 };
        }
    }
}

/// The top (`upper`) or bottom of the latest order block: the last falling bar before a close above the `n` bars before it
/// (`buys`), or the last rising one before a close below them. It counts from the bar after that close, up to and with the
/// one that closes through it. Zero where there is none.
pub fn order_block(opens: &[f64], highs: &[f64], lows: &[f64], closes: &[f64], n: usize, buys: bool, upper: bool, out: &mut [f64]) {
    let mut top: f64 = 0.0;
    let mut bottom: f64 = 0.0;
    for i in 0..closes.len() {
        out[i] = if upper { top } else { bottom };
        if (buys && closes[i] < bottom) || (!buys && closes[i] > top) {
            top = 0.0;
            bottom = 0.0;
        }
        if n > 0 && i >= n {
            let mut breaks: bool = true;
            let mut block: usize = i;
            for j in (i - n)..i {
                if (buys && closes[i] <= highs[j]) || (!buys && closes[i] >= lows[j]) {
                    breaks = false;
                }
                if (buys && closes[j] < opens[j]) || (!buys && closes[j] > opens[j]) {
                    block = j;
                }
            }
            if breaks && block < i {
                top = highs[block];
                bottom = lows[block];
            }
        }
    }
}
