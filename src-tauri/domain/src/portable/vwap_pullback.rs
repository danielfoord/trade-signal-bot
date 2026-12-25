/// A pullback to the day's VWAP, in the direction of its trend. The rules and the numbers in them are those of "GlowVwap |
/// Anchored VWAP Pullback Strategy" by blitz_algo on TradingView, with its default settings; the code is our own. As
/// everywhere here, the stop and the target are judged at closes.
///
/// `sides`: 0 both, 1 long only, 2 short only. `bias`, by how far today's VWAP has moved from yesterday's: 0 none, 1 no
/// position against a move, 2 only with one. `target` is in times the risk. `days` are those of `trading_day`. Bars without
/// volume count the same. `vwap` gets the average itself, and `out` the position to hold at each close.
pub fn vwap_pullback(
    opens: &[f64],
    highs: &[f64],
    lows: &[f64],
    closes: &[f64],
    volumes: &[f64],
    days: &[i32],
    bar_minutes: i32,
    sides: i32,
    bias: i32,
    target: f64,
    can_short: bool,
    vwap: &mut [f64],
    out: &mut [i32],
) {
    let len: usize = closes.len();
    // An hour, and three bars at least.
    let mut ripe: i32 = (59 + bar_minutes) / bar_minutes;
    if ripe < 3 {
        ripe = 3;
    }
    let mut flips: Vec<i32> = vec![0; len];
    let mut atr: f64 = 0.0;

    // The day so far. Prices are kept as differences from its first one, which loses less to rounding.
    let mut first: f64 = 0.0;
    let mut weight: f64 = 0.0;
    let mut moved: f64 = 0.0;
    let mut squares: f64 = 0.0;
    let mut bars: i32 = 0;
    let mut average: f64 = 0.0;
    let mut deviation: f64 = 0.0;
    let mut above: i32 = 0;
    let mut below: i32 = 0;
    let mut trend: i32 = 0;
    let mut last_side: i32 = 0;
    let mut trades: i32 = 0;

    // The day before, if there was one.
    let mut old_average: f64 = 0.0;
    let mut old_deviation: f64 = 0.0;
    let mut old_weight: f64 = 0.0;

    let mut position: i32 = 0;
    let mut decided: usize = 0;
    let mut risk: f64 = 0.0;
    let mut safe: bool = false;

    for i in 0..len {
        let mut range: f64 = highs[i] - lows[i];
        if i > 0 {
            range = range.max((highs[i] - closes[i - 1]).abs()).max((lows[i] - closes[i - 1]).abs());
        }
        atr = if i < 14 { atr + range / 14.0 } else { (atr * 13.0 + range) / 14.0 };

        let price: f64 = (highs[i] + lows[i] + closes[i]) / 3.0;
        let new_day: bool = i == 0 || days[i] != days[i - 1];
        if new_day {
            let known: bool = bars >= 3 && deviation > 0.0;
            old_average = average;
            old_deviation = deviation;
            old_weight = if known { weight } else { 0.0 };
            first = price;
            weight = 0.0;
            moved = 0.0;
            squares = 0.0;
            bars = 0;
            above = 0;
            below = 0;
            trend = 0;
            last_side = 0;
            trades = 0;
        }
        let counts: f64 = if volumes[i] > 0.0 { volumes[i] } else { 1.0 };
        weight += counts;
        moved += counts * (price - first);
        squares += counts * (price - first) * (price - first);
        bars += 1;
        average = first + moved / weight;
        deviation = (squares / weight - (moved / weight) * (moved / weight)).max(0.0).sqrt();
        vwap[i] = average;

        let wide: f64 = deviation.max(if i < 13 { 0.0 } else { 0.4 * atr });
        let ready: bool = i >= 13 && bars >= ripe && wide > 0.0;
        let clear: f64 = 0.15 * wide;
        let gap: f64 = closes[i] - average;

        // Two closes in a row clear of the VWAP make a trend, and three changes of side in 14 bars unmake it.
        above = if gap > clear { above + 1 } else { 0 };
        below = if gap < -clear { below + 1 } else { 0 };
        if ready && above >= 2 {
            trend = 1;
        } else if ready && below >= 2 {
            trend = -1;
        }
        if ready && (above > 0 || below > 0) {
            let side: i32 = if above > 0 { 1 } else { -1 };
            if last_side != 0 && side != last_side {
                flips[i] = 1;
            }
            last_side = side;
        }
        let mut changes: i32 = 0;
        for j in (i - i.min(13))..=i {
            changes += flips[j];
        }
        let slope: f64 = if bars > 5 { average - vwap[i - 5] } else { 0.0 };

        // Whether the day's VWAP has left yesterday's, on its own and with yesterday's volume counted in.
        let mut migration: i32 = 0;
        if old_weight > 0.0 {
            let shift: f64 = (average - old_average) / old_deviation;
            if shift.abs() >= 1.0 && (shift * weight / (old_weight + weight)).abs() >= 0.2 {
                migration = if shift > 0.0 { 1 } else { -1 };
            }
        }

        if position != 0 {
            // It was filled at the open after the close that decided it.
            let gain: f64 = (closes[i] - opens[decided + 1]) * position as f64;
            let floor: f64 = if safe { 0.0 } else { -risk };
            if new_day || gain <= floor || gain >= target * risk || (position == 1 && below >= 2) || (position == -1 && above >= 2) {
                position = 0;
            } else if gain >= risk {
                safe = true;
            }
        } else if ready && changes < 3 && trades < 2 {
            let least: f64 = 0.75 * atr;
            let most: f64 = 3.0 * atr;
            let free: bool = bias == 0 || old_weight == 0.0;
            let buys: bool = sides != 2
                && trend == 1
                && slope > 0.0
                && lows[i] - average <= 0.5 * wide
                && lows[i] - average >= -wide
                && gap > clear
                && gap < 2.0 * wide
                && closes[i] > opens[i]
                && (free || migration == 1 || (bias == 1 && migration == 0));
            let sells: bool = can_short
                && sides != 1
                && trend == -1
                && slope < 0.0
                && highs[i] - average >= -0.5 * wide
                && highs[i] - average <= wide
                && gap < -clear
                && gap > -2.0 * wide
                && closes[i] < opens[i]
                && (free || migration == -1 || (bias == 1 && migration == 0));
            // The stop is one band beyond the VWAP.
            let room: f64 = (gap.abs() + wide).max(least);
            if (buys || sells) && room <= most {
                position = if buys { 1 } else { -1 };
                decided = i;
                risk = room;
                safe = false;
                trades += 1;
            }
        }
        out[i] = position;
    }
}
