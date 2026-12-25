//! A strategy of the user's own: when to open and close, as conditions on prices and indicators.

use crate::{
    DomainError,
    market::{Candle, Series},
    portable::rules::{operand, rules},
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
        }
    }

    /// None where it isn't ready yet.
    pub fn values(self, series: &Series) -> Vec<Option<f64>> {
        let (kind, period, number) = self.parts();
        let [opens, highs, lows, closes] = prices(series);
        let mut out = vec![0.0; series.len()];
        let ready = operand(kind, period, number, &opens, &highs, &lows, &closes, &mut out);
        out.into_iter().enumerate().map(|(i, v)| (i >= ready).then_some(v)).collect()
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
            if !opens.is_empty() && closes.is_empty() && self.stop_pct == 0.0 && self.target_pct == 0.0 {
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
            let drawn = matches!(o, Operand::Sma { .. } | Operand::Ema { .. } | Operand::HighestHigh { .. } | Operand::LowestLow { .. });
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
        if self.target_pct > 0.0 {
            said.push(format!("Take profit at a close {}% in its favour", self.target_pct));
        }
        said
    }

    /// The candles needed before every condition can be judged.
    pub fn warm_up(&self) -> usize {
        self.operands().map(|side| side.parts().1).max().unwrap_or(1) + 1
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
    pub fn stances(&self, series: &Series, can_short: bool) -> Vec<Stance> {
        let [opens, highs, lows, closes] = prices(series);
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
            can_short,
            &mut signs,
        );
        signs.into_iter().map(Stance::from_sign).collect()
    }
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
        assert_eq!(simple().stances(&s, true), [Flat, Long, Long, Flat, Long]);
        let mut both = simple();
        both.open_long.extend(when(Close, Above, number(12.0)));
        assert_eq!(both.stances(&s, true), [Flat; 5]);
        let mut either = simple();
        either.close_long.extend(when(Close, Below, number(10.0)));
        assert_eq!(either.stances(&s, true), [Flat, Long, Flat, Flat, Long]);
    }

    #[test]
    fn a_stop_or_target_waits_for_a_fresh_signal() {
        let stopped = Rules { stop_pct: 10.0, ..simple() };
        assert_eq!(stopped.stances(&series(&[20.0, 17.0, 18.0, 9.0, 11.0]), true), [Long, Flat, Flat, Flat, Long]);
        let reached = Rules { target_pct: 10.0, ..simple() };
        assert_eq!(reached.stances(&series(&[20.0, 21.0, 22.5, 23.0]), true), [Long, Long, Flat, Flat]);
    }

    #[test]
    fn a_short_gains_as_the_price_falls_and_stocks_have_none() {
        let short =
            Rules { open_short: when(Close, Below, number(100.0)), stop_pct: 10.0, target_pct: 20.0, name: "S".into(), ..Rules::default() };
        assert_eq!(short.stances(&series(&[50.0, 45.0, 39.0]), true), [Short, Short, Flat]);
        assert_eq!(short.stances(&series(&[50.0, 56.0]), true), [Short, Flat]);
        assert_eq!(short.stances(&series(&[50.0, 45.0, 39.0]), false), [Flat; 3]);
    }

    #[test]
    fn a_breakout_and_a_cross_look_at_the_bars_before() {
        // A fixture's high is one above its close.
        let breakout = Rules { open_long: when(Close, Above, HighestHigh { period: 2 }), ..simple() };
        assert_eq!(breakout.stances(&series(&[20.0, 20.0, 20.5, 25.0]), true), [Flat, Flat, Flat, Long]);
        let cross = Rules { open_long: when(Close, CrossesAbove, number(10.0)), ..simple() };
        assert_eq!(cross.stances(&series(&[11.0, 12.0, 9.0, 11.0]), true), [Flat, Flat, Flat, Long]);
    }

    fn rich() -> Rules {
        Rules {
            name: "Rich".into(),
            stop_pct: 4.0,
            target_pct: 9.0,
            open_long: [when(Ema { period: 5 }, Above, Sma { period: 20 }), when(Rsi { period: 14 }, Below, number(70.0))].concat(),
            close_long: when(Close, CrossesBelow, LowestLow { period: 10 }),
            open_short: when(Ema { period: 5 }, CrossesBelow, Sma { period: 20 }),
            close_short: when(Close, Above, HighestHigh { period: 10 }),
        }
    }

    #[test]
    fn a_later_candle_never_changes_an_earlier_stance() {
        let all = wave(300);
        let full = rich().stances(&all, true);
        assert!(full.contains(&Long) && full.contains(&Short));
        for n in [1, 21, 50, 137, 299] {
            assert_eq!(rich().stances(&Series::new(all.candles()[..n].to_vec()), true), full[..n]);
        }
        assert!(rich().stances(&Series::default(), true).is_empty());
        assert_eq!(rich().warm_up(), 21);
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
