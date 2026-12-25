const SIDES = "{SIDES}";    // "both", "long" or "short"
const BIAS = "{BIAS}";    // "block" trades against a move of the VWAP from yesterday's, "require" one, or "off"
const TARGET = {TARGET};    // take profit, in times the risk

// What to remember from one candle to the next, as `this`.
fn start() {
    #{
        atr: 0.0,
        flips: [],         // which of the last 14 candles changed sides

        // The day so far.
        first: 0.0, weight: 0.0, moved: 0.0, squares: 0.0,
        bars: 0, average: 0.0, deviation: 0.0, averages: [],
        above: 0, below: 0, trend: 0, last_side: 0, trades: 0,

        // The day before.
        old_average: 0.0, old_deviation: 0.0, old_weight: 0.0,

        // The open position.
        risk: 0.0, safe: false,
    }
}

// Runs at every candle's close and gives the position to hold: LONG, FLAT or SHORT.
fn candle() {
    // Average true range of 14 candles.
    let range = high - low;
    if bar_index > 0 {
        range = max(max(range, abs(high - close(1))), abs(low - close(1)));
    }
    this.atr = if bar_index < 14 { this.atr + range / 14.0 } else { (this.atr * 13.0 + range) / 14.0 };

    let price = (high + low + close) / 3.0;
    if new_day {
        let known = this.bars >= 3 && this.deviation > 0.0;
        this.old_average = this.average;
        this.old_deviation = this.deviation;
        this.old_weight = if known { this.weight } else { 0.0 };
        this.first = price;
        this.weight = 0.0;
        this.moved = 0.0;
        this.squares = 0.0;
        this.bars = 0;
        this.averages = [];
        this.above = 0;
        this.below = 0;
        this.trend = 0;
        this.last_side = 0;
        this.trades = 0;
    }

    // The day's VWAP and its standard deviation. Candles without volume count the same.
    let counts = if volume > 0.0 { volume } else { 1.0 };
    let off = price - this.first;
    this.weight += counts;
    this.moved += counts * off;
    this.squares += counts * off * off;
    this.bars += 1;
    let mean = this.moved / this.weight;
    this.average = this.first + mean;
    this.deviation = max(this.squares / this.weight - mean * mean, 0.0).sqrt();
    this.averages.push(this.average);
    if !new_day { plot("VWAP", this.average); }

    let wide = max(this.deviation, if bar_index < 13 { 0.0 } else { 0.4 * this.atr });
    // An hour into the day, and three candles at least.
    let ripe = max((59 + bar_minutes) / bar_minutes, 3);
    let ready = bar_index >= 13 && this.bars >= ripe && wide > 0.0;
    let clear = 0.15 * wide;
    let gap = close - this.average;

    // Two closes in a row clear of the VWAP make a trend.
    this.above = if gap > clear { this.above + 1 } else { 0 };
    this.below = if gap < -clear { this.below + 1 } else { 0 };
    if ready && this.above >= 2 {
        this.trend = 1;
    } else if ready && this.below >= 2 {
        this.trend = -1;
    }

    // Three changes of side in 14 candles mean there is none.
    let flipped = 0;
    if ready && (this.above > 0 || this.below > 0) {
        let side = if this.above > 0 { 1 } else { -1 };
        if this.last_side != 0 && side != this.last_side { flipped = 1; }
        this.last_side = side;
    }
    this.flips.push(flipped);
    if this.flips.len() > 14 { this.flips.remove(0); }
    let changes = 0;
    for f in this.flips { changes += f; }

    let slope = if this.bars > 5 { this.average - this.averages[this.bars - 6] } else { 0.0 };

    // Whether the VWAP has left yesterday's, on its own and with yesterday's volume counted in.
    let migration = 0;
    if this.old_weight > 0.0 {
        let shift = (this.average - this.old_average) / this.old_deviation;
        if abs(shift) >= 1.0 && abs(shift * this.weight / (this.old_weight + this.weight)) >= 0.2 {
            migration = if shift > 0.0 { 1 } else { -1 };
        }
    }

    if position != FLAT {
        let gain = (close - entry) * position;
        let floor = if this.safe { 0.0 } else { -this.risk };
        let wrong_side = (position == LONG && this.below >= 2) || (position == SHORT && this.above >= 2);
        if new_day || gain <= floor || gain >= TARGET * this.risk || wrong_side {
            return FLAT;
        }
        // After a gain of once the risk, the stop moves to the entry price.
        if gain >= this.risk { this.safe = true; }
        return position;
    }

    if !ready || changes >= 3 || this.trades >= 2 { return FLAT; }

    let free = BIAS == "off" || this.old_weight == 0.0;
    let buys = SIDES != "short"
        && this.trend == 1
        && slope > 0.0
        && low - this.average <= 0.5 * wide
        && low - this.average >= -wide
        && gap > clear
        && gap < 2.0 * wide
        && close > open
        && (free || migration == 1 || (BIAS == "block" && migration == 0));
    let sells = can_short
        && SIDES != "long"
        && this.trend == -1
        && slope < 0.0
        && high - this.average >= -0.5 * wide
        && high - this.average <= wide
        && gap < -clear
        && gap > -2.0 * wide
        && close < open
        && (free || migration == -1 || (BIAS == "block" && migration == 0));

    // The stop is one band beyond the VWAP, and no further than three average ranges.
    let room = max(abs(gap) + wide, 0.75 * this.atr);
    if (buys || sells) && room <= 3.0 * this.atr {
        this.risk = room;
        this.safe = false;
        this.trades += 1;
        return if buys { LONG } else { SHORT };
    }
    FLAT
}
