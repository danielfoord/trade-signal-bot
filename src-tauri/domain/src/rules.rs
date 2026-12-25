//! A strategy of the user's own: when to open and close, as conditions on prices and indicators.

use crate::{
    DomainError,
    market::{AssetClass, Candle, Series, Timeframe},
    portable::rules::{missing, operand, rules},
    session::{self, Session},
    strategy::Stance,
};
use serde::{Deserialize, Serialize};
use std::fmt;

const LONGEST_NAME: usize = 60;
const LONGEST_PERIOD: usize = 1000;
/// In one part of a strategy.
const MOST_CONDITIONS: usize = 8;

/// One side of a condition.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operand {
    Number {
        value: f64,
    },
    Open,
    High,
    Low,
    Close,
    Sma {
        period: usize,
    },
    Ema {
        period: usize,
    },
    Rsi {
        period: usize,
    },
    /// Of the bars before, without the one being looked at.
    HighestHigh {
        period: usize,
    },
    LowestLow {
        period: usize,
    },
    /// Of the first so many minutes of the session, once they are over.
    OpeningHigh {
        period: usize,
    },
    OpeningLow {
        period: usize,
    },
    /// Of the whole day before, which ended at 17:00 in New York.
    PreviousHigh,
    PreviousLow,
    /// The simple average and so many standard deviations.
    BollingerUpper {
        period: usize,
        value: f64,
    },
    BollingerLower {
        period: usize,
        value: f64,
    },
}

impl Operand {
    /// As the portable code has them: kind, period and number.
    fn parts(self) -> (i32, usize, f64) {
        match self {
            Self::Number { value } => (0, 1, value),
            Self::Open => (1, 1, 0.0),
            Self::High => (2, 1, 0.0),
            Self::Low => (3, 1, 0.0),
            Self::Close => (4, 1, 0.0),
            Self::Sma { period } => (5, period, 0.0),
            Self::Ema { period } => (6, period, 0.0),
            Self::Rsi { period } => (7, period, 0.0),
            Self::HighestHigh { period } => (8, period, 0.0),
            Self::LowestLow { period } => (9, period, 0.0),
            Self::OpeningHigh { period } => (10, period, 0.0),
            Self::OpeningLow { period } => (11, period, 0.0),
            Self::PreviousHigh => (12, 1, 0.0),
            Self::PreviousLow => (13, 1, 0.0),
            Self::BollingerUpper { period, value } => (14, period, value),
            Self::BollingerLower { period, value } => (15, period, value),
        }
    }

    /// The minutes of an opening range.
    fn opening(self) -> Option<usize> {
        match self {
            Self::OpeningHigh { period } | Self::OpeningLow { period } => Some(period),
            _ => None,
        }
    }

    /// None where it isn't ready yet.
    pub fn values(self, series: &Series, session: Session) -> Vec<Option<f64>> {
        let (kind, period, number) = self.parts();
        let [opens, highs, lows, closes] = prices(series);
        let mut out = vec![0.0; series.len()];
        let clock = session::of(series, Timeframe::M15, session);
        let ready = operand(kind, period, number, &opens, &highs, &lows, &closes, &clock.session, &clock.days, &mut out);
        out.into_iter().enumerate().map(|(i, v)| (i >= ready && !missing(kind, v)).then_some(v)).collect()
    }
}

/// Opens, highs, lows and closes.
fn prices(series: &Series) -> [Vec<f64>; 4] {
    let of = |price: fn(&Candle) -> f64| series.candles().iter().map(price).collect();
    [of(|c| c.open), of(|c| c.high), of(|c| c.low), of(|c| c.close)]
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number { value } => write!(f, "{value}"),
            Self::Open => f.write_str("open"),
            Self::High => f.write_str("high"),
            Self::Low => f.write_str("low"),
            Self::Close => f.write_str("close"),
            Self::Sma { period } => write!(f, "SMA({period})"),
            Self::Ema { period } => write!(f, "EMA({period})"),
            Self::Rsi { period } => write!(f, "RSI({period})"),
            Self::HighestHigh { period } => write!(f, "highest high of the last {period} bars"),
            Self::LowestLow { period } => write!(f, "lowest low of the last {period} bars"),
            Self::OpeningHigh { period } => write!(f, "high of the first {period} minutes"),
            Self::OpeningLow { period } => write!(f, "low of the first {period} minutes"),
            Self::PreviousHigh => f.write_str("high of the day before"),
            Self::PreviousLow => f.write_str("low of the day before"),
            Self::BollingerUpper { period, value } => write!(f, "upper Bollinger Band({period}, {value})"),
            Self::BollingerLower { period, value } => write!(f, "lower Bollinger Band({period}, {value})"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Above,
    Below,
    CrossesAbove,
    CrossesBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub left: Operand,
    pub is: Comparison,
    pub right: Operand,
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let is = match self.is {
            Comparison::Above => "is above",
            Comparison::Below => "is below",
            Comparison::CrossesAbove => "crosses above",
            Comparison::CrossesBelow => "crosses below",
        };
        write!(f, "{} {is} {}", self.left, self.right)
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub name: String,
    /// In percent from the close that opened the position, judged at closes. Zero is none.
    #[serde(default)]
    pub stop_pct: f64,
    #[serde(default)]
    pub target_pct: f64,
    /// One position a day at most, opened and closed within the session.
    #[serde(default)]
    pub day_trade: bool,
    /// The one its opening range and its trades of the day go by.
    #[serde(default)]
    pub session: Session,
    /// All of these have to hold to open.
    #[serde(default)]
    pub open_long: Vec<Condition>,
    /// Any of these closes.
    #[serde(default)]
    pub close_long: Vec<Condition>,
    #[serde(default)]
    pub open_short: Vec<Condition>,
    #[serde(default)]
    pub close_short: Vec<Condition>,
}

/// The conditions as the portable code takes them, one entry each.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub parts: Vec<i32>,
    pub left_kinds: Vec<i32>,
    pub left_periods: Vec<usize>,
    pub left_numbers: Vec<f64>,
    pub comparisons: Vec<i32>,
    pub right_kinds: Vec<i32>,
    pub right_periods: Vec<usize>,
    pub right_numbers: Vec<f64>,
}

impl Rules {
    fn all(&self) -> [&Vec<Condition>; 4] {
        [&self.open_long, &self.close_long, &self.open_short, &self.close_short]
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        let fail = |why| Err(DomainError::InvalidStrategy(why));
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > LONGEST_NAME || name.chars().any(char::is_control) {
            return fail("give it a name of at most 60 characters");
        }
        if self.open_long.is_empty() && self.open_short.is_empty() {
            return fail("it needs a condition to open a position on");
        }
        if ![self.stop_pct, self.target_pct].iter().all(|p| (0.0..=1000.0).contains(p)) || self.stop_pct >= 100.0 {
            return fail("the stop is 0 to under 100 percent, and the target 0 to 1000");
        }
        for (opens, closes) in [(&self.open_long, &self.close_long), (&self.open_short, &self.close_short)] {
            if !opens.is_empty() && closes.is_empty() && !self.day_trade && self.stop_pct == 0.0 && self.target_pct == 0.0 {
                return fail("each side it opens needs a way out: a closing condition, a stop or a target");
            }
        }
        if self.all().iter().any(|part| part.len() > MOST_CONDITIONS) {
            return fail("each part has at most 8 conditions");
        }
        for condition in self.all().into_iter().flatten() {
            if condition.left == condition.right {
                return fail("a condition compares something with itself");
            }
            for side in [condition.left, condition.right] {
                let (_, period, number) = side.parts();
                if !(1..=LONGEST_PERIOD).contains(&period) {
                    return fail("periods run from 1 to 1000 bars");
                }
                if matches!(side, Operand::BollingerUpper { .. } | Operand::BollingerLower { .. }) && !(0.1..=10.0).contains(&number) {
                    return fail("a Bollinger Band is 0.1 to 10 standard deviations wide");
                }
                if !number.is_finite() {
                    return fail("a number in a condition can't be used");
                }
            }
        }
        Ok(())
    }

    fn operands(&self) -> impl Iterator<Item = Operand> {
        self.all().into_iter().flatten().flat_map(|c| [c.left, c.right])
    }

    /// The averages, highs and lows it uses, each once.
    pub(crate) fn on_the_price(&self) -> Vec<Operand> {
        let mut found = Vec::new();
        for o in self.operands() {
            let drawn = matches!(
                o,
                Operand::Sma { .. }
                    | Operand::Ema { .. }
                    | Operand::HighestHigh { .. }
                    | Operand::LowestLow { .. }
                    | Operand::OpeningHigh { .. }
                    | Operand::OpeningLow { .. }
                    | Operand::PreviousHigh
                    | Operand::PreviousLow
                    | Operand::BollingerUpper { .. }
                    | Operand::BollingerLower { .. }
            );
            if drawn && !found.contains(&o) {
                found.push(o);
            }
        }
        found
    }

    pub(crate) fn rsi_period(&self) -> Option<usize> {
        self.operands().find_map(|o| if let Operand::Rsi { period } = o { Some(period) } else { None })
    }

    /// What it does, a sentence for each part.
    pub fn sentences(&self) -> Vec<String> {
        let list = |conditions: &[Condition], word: &str| conditions.iter().map(Condition::to_string).collect::<Vec<_>>().join(word);
        let mut said = Vec::new();
        for (side, opens, closes) in [("long", &self.open_long, &self.close_long), ("short", &self.open_short, &self.close_short)] {
            if !opens.is_empty() {
                said.push(format!("Go {side} when {}", list(opens, " and ")));
                if !closes.is_empty() {
                    said.push(format!("Close the {side} when {}", list(closes, " or ")));
                }
            }
        }
        if self.stop_pct > 0.0 {
            said.push(format!("Stop out at a close {}% against the position", self.stop_pct));
        }
        if self.day_trade {
            said.push(format!("One trade a day at most, closed before the {} session ends", self.session.name()));
        } else if self.operands().any(|o| o.opening().is_some()) {
            said.push(format!("The first minutes are those of the {} session", self.session.name()));
        }
        if self.target_pct > 0.0 {
            said.push(format!("Take profit at a close {}% in its favour", self.target_pct));
        }
        said
    }

    /// The candles needed before every condition can be judged.
    pub fn warm_up(&self) -> usize {
        self.operands().filter(|o| o.opening().is_none()).map(|side| side.parts().1).max().unwrap_or(1) + 1
    }

    /// Whether candles of this length, of such an instrument, can show what it looks at.
    pub fn fits(&self, timeframe: Timeframe, class: AssetClass) -> Result<(), DomainError> {
        let of_a_session = self.day_trade || self.operands().any(|o| o.opening().is_some());
        if of_a_session && self.session == Session::London && class == AssetClass::Stock {
            return Err(DomainError::Unfit(
                "this strategy follows the London session, which opens before US stocks trade: use it for forex or commodities",
            ));
        }
        let bar = timeframe.duration().num_minutes() as usize;
        let range = self.operands().filter_map(Operand::opening).all(|minutes| minutes % bar == 0);
        let by_the_day = self.day_trade || self.operands().any(|o| matches!(o, Operand::PreviousHigh | Operand::PreviousLow));
        if range && (!by_the_day || bar <= 60) {
            return Ok(());
        }
        Err(DomainError::Unfit("this strategy follows the trading day, so it needs shorter candles: use 15m or less"))
    }

    pub fn table(&self) -> Table {
        let mut table = Table::default();
        for (part, conditions) in (0..).zip(self.all()) {
            for condition in conditions {
                let (left, right) = (condition.left.parts(), condition.right.parts());
                table.parts.push(part);
                table.left_kinds.push(left.0);
                table.left_periods.push(left.1);
                table.left_numbers.push(left.2);
                table.comparisons.push(condition.is as i32);
                table.right_kinds.push(right.0);
                table.right_periods.push(right.1);
                table.right_numbers.push(right.2);
            }
        }
        table
    }

    /// The position to hold, decided at each candle's close.
    pub fn stances(&self, series: &Series, timeframe: Timeframe, can_short: bool) -> Vec<Stance> {
        let [opens, highs, lows, closes] = prices(series);
        let clock = session::of(series, timeframe, self.session);
        let t = self.table();
        let mut signs = vec![0; series.len()];
        rules(
            &opens,
            &highs,
            &lows,
            &closes,
            &t.parts,
            &t.left_kinds,
            &t.left_periods,
            &t.left_numbers,
            &t.comparisons,
            &t.right_kinds,
            &t.right_periods,
            &t.right_numbers,
            self.stop_pct,
            self.target_pct,
            &clock.session,
            &clock.over,
            &clock.days,
            self.day_trade,
            can_short,
            &mut signs,
        );
        signs.into_iter().map(Stance::from_sign).collect()
    }
}

/// Strategies to start from.
pub fn presets() -> Vec<Rules> {
    use Comparison::{Above, Below, CrossesAbove, CrossesBelow};
    use Operand::*;
    let when = |left, is, right| vec![Condition { left, is, right }];
    let number = |value| Number { value };
    vec![
        Rules {
            name: "30-minute opening range breakout".into(),
            day_trade: true,
            open_long: when(Close, Above, OpeningHigh { period: 30 }),
            close_long: when(Close, Below, OpeningLow { period: 30 }),
            open_short: when(Close, Below, OpeningLow { period: 30 }),
            close_short: when(Close, Above, OpeningHigh { period: 30 }),
            ..Rules::default()
        },
        Rules {
            name: "Average crossover".into(),
            open_long: when(Ema { period: 20 }, CrossesAbove, Ema { period: 50 }),
            close_long: when(Ema { period: 20 }, CrossesBelow, Ema { period: 50 }),
            open_short: when(Ema { period: 20 }, CrossesBelow, Ema { period: 50 }),
            close_short: when(Ema { period: 20 }, CrossesAbove, Ema { period: 50 }),
            ..Rules::default()
        },
        Rules {
            name: "20-bar breakout".into(),
            open_long: when(Close, Above, HighestHigh { period: 20 }),
            close_long: when(Close, Below, LowestLow { period: 10 }),
            open_short: when(Close, Below, LowestLow { period: 20 }),
            close_short: when(Close, Above, HighestHigh { period: 10 }),
            ..Rules::default()
        },
        Rules {
            name: "RSI dip in an uptrend".into(),
            stop_pct: 5.0,
            open_long: [when(Rsi { period: 14 }, Below, number(35.0)), when(Close, Above, Sma { period: 200 })].concat(),
            close_long: when(Rsi { period: 14 }, Above, number(60.0)),
            ..Rules::default()
        },
        Rules {
            name: "Golden cross".into(),
            open_long: when(Sma { period: 50 }, CrossesAbove, Sma { period: 200 }),
            close_long: when(Sma { period: 50 }, CrossesBelow, Sma { period: 200 }),
            ..Rules::default()
        },
        Rules {
            name: "RSI(2) pullback".into(),
            open_long: [when(Rsi { period: 2 }, Below, number(10.0)), when(Close, Above, Sma { period: 200 })].concat(),
            close_long: when(Close, Above, Sma { period: 5 }),
            open_short: [when(Rsi { period: 2 }, Above, number(90.0)), when(Close, Below, Sma { period: 200 })].concat(),
            close_short: when(Close, Below, Sma { period: 5 }),
            ..Rules::default()
        },
        // Back inside the day before is a breakout that failed.
        Rules {
            name: "Previous day breakout".into(),
            day_trade: true,
            open_long: when(Close, Above, PreviousHigh),
            close_long: when(Close, Below, PreviousHigh),
            open_short: when(Close, Below, PreviousLow),
            close_short: when(Close, Above, PreviousLow),
            ..Rules::default()
        },
        Rules {
            name: "Bollinger Band reversal".into(),
            stop_pct: 3.0,
            open_long: when(Close, CrossesAbove, BollingerLower { period: 20, value: 2.0 }),
            close_long: when(Close, Above, Sma { period: 20 }),
            open_short: when(Close, CrossesBelow, BollingerUpper { period: 20, value: 2.0 }),
            close_short: when(Close, Below, Sma { period: 20 }),
            ..Rules::default()
        },
        Rules {
            name: "London open breakout".into(),
            day_trade: true,
            session: Session::London,
            open_long: when(Close, Above, OpeningHigh { period: 30 }),
            close_long: when(Close, Below, OpeningLow { period: 30 }),
            open_short: when(Close, Below, OpeningLow { period: 30 }),
            close_short: when(Close, Above, OpeningHigh { period: 30 }),
            ..Rules::default()
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::fixtures::{series, wave};
    use Comparison::*;
    use Operand::*;
    use Stance::{Flat, Long, Short};

    fn when(left: Operand, is: Comparison, right: Operand) -> Vec<Condition> {
        vec![Condition { left, is, right }]
    }

    fn number(value: f64) -> Operand {
        Number { value }
    }

    /// Long above 10, out below 8.
    fn simple() -> Rules {
        Rules {
            name: "Simple".into(),
            open_long: when(Close, Above, number(10.0)),
            close_long: when(Close, Below, number(8.0)),
            ..Rules::default()
        }
    }

    #[test]
    fn it_opens_when_all_hold_and_closes_when_any_does() {
        let s = series(&[9.0, 11.0, 9.0, 7.0, 11.0]);
        assert_eq!(simple().stances(&s, Timeframe::D1, true), [Flat, Long, Long, Flat, Long]);
        let mut both = simple();
        both.open_long.extend(when(Close, Above, number(12.0)));
        assert_eq!(both.stances(&s, Timeframe::D1, true), [Flat; 5]);
        let mut either = simple();
        either.close_long.extend(when(Close, Below, number(10.0)));
        assert_eq!(either.stances(&s, Timeframe::D1, true), [Flat, Long, Flat, Flat, Long]);
    }

    #[test]
    fn a_stop_or_target_waits_for_a_fresh_signal() {
        let stopped = Rules { stop_pct: 10.0, ..simple() };
        assert_eq!(stopped.stances(&series(&[20.0, 17.0, 18.0, 9.0, 11.0]), Timeframe::D1, true), [Long, Flat, Flat, Flat, Long]);
        let reached = Rules { target_pct: 10.0, ..simple() };
        assert_eq!(reached.stances(&series(&[20.0, 21.0, 22.5, 23.0]), Timeframe::D1, true), [Long, Long, Flat, Flat]);
    }

    #[test]
    fn a_short_gains_as_the_price_falls_and_stocks_have_none() {
        let short =
            Rules { open_short: when(Close, Below, number(100.0)), stop_pct: 10.0, target_pct: 20.0, name: "S".into(), ..Rules::default() };
        assert_eq!(short.stances(&series(&[50.0, 45.0, 39.0]), Timeframe::D1, true), [Short, Short, Flat]);
        assert_eq!(short.stances(&series(&[50.0, 56.0]), Timeframe::D1, true), [Short, Flat]);
        assert_eq!(short.stances(&series(&[50.0, 45.0, 39.0]), Timeframe::D1, false), [Flat; 3]);
    }

    #[test]
    fn a_breakout_and_a_cross_look_at_the_bars_before() {
        // A fixture's high is one above its close.
        let breakout = Rules { open_long: when(Close, Above, HighestHigh { period: 2 }), ..simple() };
        assert_eq!(breakout.stances(&series(&[20.0, 20.0, 20.5, 25.0]), Timeframe::D1, true), [Flat, Flat, Flat, Long]);
        let cross = Rules { open_long: when(Close, CrossesAbove, number(10.0)), ..simple() };
        assert_eq!(cross.stances(&series(&[11.0, 12.0, 9.0, 11.0]), Timeframe::D1, true), [Flat, Flat, Flat, Long]);
    }

    fn rich() -> Rules {
        Rules {
            name: "Rich".into(),
            stop_pct: 4.0,
            target_pct: 9.0,
            day_trade: false,
            session: Session::NewYork,
            open_long: [when(Ema { period: 5 }, Above, Sma { period: 20 }), when(Rsi { period: 14 }, Below, number(70.0))].concat(),
            close_long: when(Close, CrossesBelow, LowestLow { period: 10 }),
            open_short: when(Ema { period: 5 }, CrossesBelow, Sma { period: 20 }),
            close_short: when(Close, Above, HighestHigh { period: 10 }),
        }
    }

    #[test]
    fn a_later_candle_never_changes_an_earlier_stance() {
        let all = wave(300);
        let full = rich().stances(&all, Timeframe::D1, true);
        assert!(full.contains(&Long) && full.contains(&Short));
        for n in [1, 21, 50, 137, 299] {
            assert_eq!(rich().stances(&Series::new(all.candles()[..n].to_vec()), Timeframe::D1, true), full[..n]);
        }
        assert!(rich().stances(&Series::default(), Timeframe::D1, true).is_empty());
        assert_eq!(rich().warm_up(), 21);
    }

    /// Two summer sessions of 15-minute bars that stay near 100, apart from the closes given by day and bar.
    fn sessions(closes: &[(usize, usize, f64)]) -> Series {
        let open = chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap().and_hms_opt(13, 30, 0).unwrap();
        let bars = (0..2).flat_map(|day| (0..26).map(move |bar| (day, bar)));
        Series::new(
            bars.map(|(day, bar)| {
                let close = closes.iter().find(|c| (c.0, c.1) == (day, bar)).map_or(100.0, |c| c.2);
                let time = open + chrono::TimeDelta::days(day as i64) + chrono::TimeDelta::minutes(15 * bar as i64);
                Candle::new(time, 100.0, close.max(101.0), close.min(99.0), close).unwrap()
            })
            .collect(),
        )
    }

    /// The bars at which the position changes, and to what.
    fn turns(stances: &[Stance]) -> Vec<(usize, Stance)> {
        (0..stances.len()).filter(|&i| stances[i] != if i == 0 { Flat } else { stances[i - 1] }).map(|i| (i, stances[i])).collect()
    }

    #[test]
    fn an_opening_range_breakout_trades_once_a_day_and_never_overnight() {
        let orb = &presets()[0];
        // The range is 99 to 101. The first close above it comes in bar 5, and bar 1 is still part of the range.
        let held = orb.stances(&sessions(&[(0, 5, 102.0), (0, 9, 103.0)]), Timeframe::M15, true);
        // Decided at the close of the last bar but one, so that it is filled within the session.
        assert_eq!(turns(&held), [(5, Long), (24, Flat)]);
        // Out through the other side, and nothing more that day; the next day starts afresh.
        let failed = orb.stances(&sessions(&[(0, 5, 102.0), (0, 8, 98.0), (0, 12, 102.0), (1, 3, 98.0)]), Timeframe::M15, true);
        assert_eq!(turns(&failed), [(5, Long), (8, Flat), (26 + 3, Short), (26 + 24, Flat)]);
        // Stocks are never short, and nothing opens too late to be closed.
        assert_eq!(turns(&orb.stances(&sessions(&[(0, 5, 98.0), (1, 24, 102.0)]), Timeframe::M15, false)), []);
        // A close beyond the opening bars' own range widens it.
        let wide = OpeningHigh { period: 30 }.values(&sessions(&[(0, 1, 104.0)]), Session::NewYork);
        assert_eq!((wide[1], wide[2], wide[25], wide[26], wide[28]), (None, Some(104.0), Some(104.0), None, Some(101.0)));
        // Without its first bar a day has no range.
        let late = Series::new(sessions(&[(0, 5, 102.0)]).candles()[1..26].to_vec());
        assert_eq!(turns(&orb.stances(&late, Timeframe::M15, true)), []);
    }

    #[test]
    fn a_range_that_was_not_there_a_bar_ago_is_not_crossed() {
        // Below the range all day, so it never crosses it.
        let days = sessions(&(1..26).map(|bar| (0, bar, 98.0)).collect::<Vec<_>>());
        let rules = Rules { open_short: when(Close, CrossesBelow, OpeningHigh { period: 30 }), ..presets()[0].clone() };
        assert_eq!(turns(&rules.stances(&Series::new(days.candles()[..26].to_vec()), Timeframe::M15, true)), []);
    }

    #[test]
    fn the_day_before_is_known_once_it_was_whole() {
        let bars = |high: f64, day: u32| {
            let from = chrono::NaiveDate::from_ymd_opt(2026, 7, day).unwrap().and_hms_opt(14, 0, 0).unwrap();
            (0..3).map(move |i| Candle::new(from + chrono::TimeDelta::hours(i), 100.0, high + i as f64, 99.0 - i as f64, 100.0).unwrap())
        };
        let series = Series::new(bars(110.0, 1).chain(bars(105.0, 2)).chain(bars(120.0, 6)).collect());
        // The first day may have begun before the data does, and the weekend between the others isn't a day.
        let (high, low) = (Some(107.0), Some(97.0));
        assert_eq!(PreviousHigh.values(&series, Session::NewYork), [None, None, None, None, None, None, high, high, high]);
        assert_eq!(PreviousLow.values(&series, Session::NewYork)[5..], [None, low, low, low]);
    }

    #[test]
    fn bollinger_bands_are_standard_deviations_from_the_average() {
        // The average is 5 and the deviation 2, the textbook's example.
        let s = series(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]);
        let last = |o: Operand| o.values(&s, Session::NewYork)[6..].to_vec();
        assert_eq!(last(BollingerUpper { period: 8, value: 2.0 }), [None, Some(9.0)]);
        assert_eq!(last(BollingerLower { period: 8, value: 1.0 }), [None, Some(3.0)]);
    }

    #[test]
    fn a_strategy_for_the_day_needs_short_candles() {
        let orb = &presets()[0];
        let (stock, forex) = (AssetClass::Stock, AssetClass::Forex);
        assert!([Timeframe::M1, Timeframe::M5, Timeframe::M15, Timeframe::M30].iter().all(|t| orb.fits(*t, stock).is_ok()));
        assert!([Timeframe::H1, Timeframe::D1].iter().all(|t| orb.fits(*t, stock).is_err()));
        assert!(simple().fits(Timeframe::W1, stock).is_ok());
        let before = Rules { open_long: when(Close, Above, PreviousHigh), ..simple() };
        assert!(before.fits(Timeframe::H1, stock).is_ok() && before.fits(Timeframe::H4, stock).is_err());
        // US stocks don't trade when London opens.
        let london = presets().pop().unwrap();
        assert!(london.fits(Timeframe::M15, forex).is_ok() && london.fits(Timeframe::M15, stock).is_err());
        assert_eq!(orb.warm_up(), 2);
    }

    #[test]
    fn the_ready_made_ones_make_sense() {
        assert_eq!(presets().len(), 9);
        assert!(presets().iter().all(|p| p.validate().is_ok()));
    }

    #[test]
    fn nonsense_is_refused() {
        assert_eq!((simple().validate(), rich().validate()), (Ok(()), Ok(())));
        let sma = |period| when(Close, Above, Sma { period });
        for bad in [
            Rules { name: " ".into(), ..simple() },
            Rules { name: "a\nb".into(), ..simple() },
            Rules { open_long: vec![], ..simple() },
            Rules { close_long: vec![], ..simple() },
            Rules { open_short: sma(5), ..simple() },
            Rules { stop_pct: 100.0, ..simple() },
            Rules { target_pct: f64::NAN, ..simple() },
            Rules { open_long: sma(0), ..simple() },
            Rules { open_long: sma(1001), ..simple() },
            Rules { open_long: when(Close, Above, Close), ..simple() },
            Rules { open_long: when(Close, Above, number(f64::INFINITY)), ..simple() },
            Rules { open_long: vec![simple().open_long[0]; 9], ..simple() },
            Rules { open_long: when(Close, Above, BollingerUpper { period: 20, value: 0.0 }), ..simple() },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_chart_gets_each_line_once_and_only_from_where_it_is_ready() {
        use crate::strategy::Plan;
        let rules = rich();
        let plan = Plan::from(&rules);
        let lines = plan.lines(&wave(30));
        let names: Vec<_> = lines.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["EMA(5)", "SMA(20)", "lowest low of the last 10 bars", "highest high of the last 10 bars"]);
        assert_eq!((lines[1].values[18], lines[1].values[19].is_some()), (None, true));
        assert_eq!((plan.rsi_period(), plan.name(), plan.sentences().len()), (14, "Rich", 6));
        assert_eq!(plan.sentences()[0], "Go long when EMA(5) is above SMA(20) and RSI(14) is below 70");
    }

    #[test]
    fn a_condition_reads_as_a_sentence() {
        assert_eq!(rich().open_long[0].to_string(), "EMA(5) is above SMA(20)");
        assert_eq!(rich().close_long[0].to_string(), "close crosses below lowest low of the last 10 bars");
    }
}
