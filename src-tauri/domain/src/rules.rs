//! A strategy of the user's own: when to open and close, as conditions on prices and indicators.

use crate::{
    DomainError,
    market::{AssetClass, Candle, Series, Timeframe},
    portable::{
        rules::{missing, operand, rules},
        vwap_pullback::vwap_pullback,
    },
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
    /// The average price by volume since the lowest low, or the highest high, of so many bars.
    VwapFromLow {
        period: usize,
    },
    VwapFromHigh {
        period: usize,
    },
    /// The last falling candle before a close above so many bars, until a close below it.
    BuyBlockTop {
        period: usize,
    },
    BuyBlockBottom {
        period: usize,
    },
    /// The last rising candle before a close below so many bars, until a close above it.
    SellBlockTop {
        period: usize,
    },
    SellBlockBottom {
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
            Self::OpeningHigh { period } => (10, period, 0.0),
            Self::OpeningLow { period } => (11, period, 0.0),
            Self::PreviousHigh => (12, 1, 0.0),
            Self::PreviousLow => (13, 1, 0.0),
            Self::BollingerUpper { period, value } => (14, period, value),
            Self::BollingerLower { period, value } => (15, period, value),
            Self::VwapFromLow { period } => (16, period, 0.0),
            Self::VwapFromHigh { period } => (17, period, 0.0),
            Self::BuyBlockTop { period } => (18, period, 0.0),
            Self::BuyBlockBottom { period } => (19, period, 0.0),
            Self::SellBlockTop { period } => (20, period, 0.0),
            Self::SellBlockBottom { period } => (21, period, 0.0),
        }
    }

    /// The minutes of an opening range.
    fn opening(self) -> Option<usize> {
        match self {
            Self::OpeningHigh { period } | Self::OpeningLow { period } => Some(period),
            _ => None,
        }
    }

    /// The candles needed before it is ready.
    pub fn warm_up(self) -> usize {
        if self.opening().is_some() { 1 } else { self.parts().1 + 1 }
    }

    /// Whether it shares the scale of the price, and isn't the price itself.
    pub fn on_the_price(self) -> bool {
        !matches!(self, Self::Number { .. } | Self::Open | Self::High | Self::Low | Self::Close | Self::Rsi { .. })
    }

    /// None where it isn't ready yet.
    pub fn values(self, series: &Series, session: Session) -> Vec<Option<f64>> {
        let (kind, period, number) = self.parts();
        let [opens, highs, lows, closes, volumes] = columns(series);
        let mut out = vec![0.0; series.len()];
        let clock = session::of(series, Timeframe::M15, session);
        let ready = operand(kind, period, number, &opens, &highs, &lows, &closes, &volumes, &clock.session, &clock.days, &mut out);
        out.into_iter().enumerate().map(|(i, v)| (i >= ready && !missing(kind, v)).then_some(v)).collect()
    }
}

/// Opens, highs, lows, closes and volumes.
fn columns(series: &Series) -> [Vec<f64>; 5] {
    let of = |price: fn(&Candle) -> f64| series.candles().iter().map(price).collect();
    [of(|c| c.open), of(|c| c.high), of(|c| c.low), of(|c| c.close), of(|c| c.volume)]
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
            Self::VwapFromLow { period } => write!(f, "VWAP from the {period}-bar low"),
            Self::VwapFromHigh { period } => write!(f, "VWAP from the {period}-bar high"),
            Self::BuyBlockTop { period } => write!(f, "top of the buy order block({period})"),
            Self::BuyBlockBottom { period } => write!(f, "bottom of the buy order block({period})"),
            Self::SellBlockTop { period } => write!(f, "top of the sell order block({period})"),
            Self::SellBlockBottom { period } => write!(f, "bottom of the sell order block({period})"),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sides {
    #[default]
    Both,
    Long,
    Short,
}

/// What a move of the VWAP away from yesterday's does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bias {
    Off,
    /// No position against it.
    #[default]
    Block,
    /// Only positions with it.
    Require,
}

/// The settings of the pullback to the day's VWAP, which keeps count of too much to be written as conditions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pullback {
    pub sides: Sides,
    pub bias: Bias,
    /// In times the distance to the stop.
    pub target_r: f64,
}

impl Default for Pullback {
    fn default() -> Self {
        Self { sides: Sides::Both, bias: Bias::Block, target_r: 2.0 }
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
    /// Decides in place of all the above, except the name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pullback: Option<Pullback>,
    /// Decides in place of all the above, except the name and the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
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
        if let Some(code) = &self.code {
            if *self != (Self { name: self.name.clone(), session: self.session, code: self.code.clone(), ..Self::default() }) {
                return fail("a strategy written in code has no conditions, stop or target of its own");
            }
            if code.trim().is_empty() || code.chars().count() > crate::code::LONGEST_CODE {
                return fail("its code is empty or too long");
            }
            return Ok(());
        }
        if let Some(pullback) = self.pullback {
            if *self != (Self { name: self.name.clone(), pullback: self.pullback, ..Self::default() }) {
                return fail("a VWAP pullback has no conditions, stop or target of its own");
            }
            if !(0.5..=10.0).contains(&pullback.target_r) {
                return fail("the target is 0.5 to 10 times the risk");
            }
            return Ok(());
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
        for o in self.operands().filter(|o| o.on_the_price()) {
            if !found.contains(&o) {
                found.push(o);
            }
        }
        found
    }

    /// The VWAP of each day, but for its first candle, so that one day's line doesn't run into the next.
    pub(crate) fn days_vwap(&self, series: &Series) -> Option<Vec<Option<f64>>> {
        self.pullback?;
        let [opens, highs, lows, closes, volumes] = columns(series);
        let days = session::of(series, Timeframe::M15, self.session).days;
        let (mut vwap, mut signs) = (vec![0.0; series.len()], vec![0; series.len()]);
        vwap_pullback(&opens, &highs, &lows, &closes, &volumes, &days, 15, 0, 0, 2.0, false, &mut vwap, &mut signs);
        Some(vwap.into_iter().enumerate().map(|(i, v)| (i > 0 && days[i] == days[i - 1]).then_some(v)).collect())
    }

    pub(crate) fn rsi_period(&self) -> Option<usize> {
        self.operands().find_map(|o| if let Operand::Rsi { period } = o { Some(period) } else { None })
    }

    pub(crate) fn weighs_by_volume(&self) -> bool {
        self.code.as_ref().is_some_and(|c| crate::code::mentions(c, &["volume", "vwap_from_low", "vwap_from_high"]))
            || self.pullback.is_some()
            || self.operands().any(|o| matches!(o, Operand::VwapFromLow { .. } | Operand::VwapFromHigh { .. }))
    }

    /// What it does, a sentence for each part.
    pub fn sentences(&self) -> Vec<String> {
        if let Some(code) = &self.code {
            return crate::code::about(code);
        }
        if let Some(Pullback { sides, bias, target_r }) = self.pullback {
            let side = match sides {
                Sides::Both => "Go long in an uptrend or short in a downtrend",
                Sides::Long => "Go long in an uptrend",
                Sides::Short => "Go short in a downtrend",
            };
            let mut said = vec![
                format!("{side}, when a candle dips to the day's VWAP and closes back on the side of the trend"),
                "The trend is two closes in a row clear of a VWAP that slopes the same way, an hour or more into the day".into(),
                format!("Stop at a close one band beyond the VWAP, or at the entry price after a gain of 1R. Take profit at {target_r}R"),
                "Close after two closes on the wrong side of the VWAP, and on the next day's first candle. Two trades a day at most".into(),
            ];
            match bias {
                Bias::Off => {}
                Bias::Block => said.push("No trade against a move of the VWAP away from yesterday's".into()),
                Bias::Require => said.push("Only trades with a move of the VWAP away from yesterday's".into()),
            }
            said.push("After GlowVwap by blitz_algo on TradingView".into());
            return said;
        }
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

    /// Whether it would open a short where that is allowed.
    pub(crate) fn goes_short(&self) -> bool {
        if let Some(code) = &self.code {
            return crate::code::mentions(code, &["SHORT"]);
        }
        self.pullback.map_or(!self.open_short.is_empty(), |p| p.sides != Sides::Long)
    }

    /// The candles needed before every condition can be judged.
    pub fn warm_up(&self) -> usize {
        if self.pullback.is_some() {
            return 15;
        }
        self.operands().filter(|o| o.opening().is_none()).map(|side| side.parts().1).max().unwrap_or(1) + 1
    }

    /// Whether candles of this length, of such an instrument, can show what it looks at.
    pub fn fits(&self, timeframe: Timeframe, class: AssetClass) -> Result<(), DomainError> {
        let says = |words: &[&str]| self.code.as_ref().is_some_and(|c| crate::code::mentions(c, words));
        let coded = says(&["new_session", "session_over", "session_minutes", "opening_high", "opening_low"]);
        let of_a_session = coded || self.day_trade || self.operands().any(|o| o.opening().is_some());
        if of_a_session && self.session == Session::London && class == AssetClass::Stock {
            return Err(DomainError::Unfit(
                "this strategy follows the London session, which opens before US stocks trade: use it for forex or commodities",
            ));
        }
        let bar = timeframe.duration().num_minutes() as usize;
        if self.pullback.is_some() && bar > 30 {
            return Err(DomainError::Unfit("this strategy follows the day's VWAP, so it needs shorter candles: use 5m or 15m"));
        }
        let range = self.operands().filter_map(Operand::opening).all(|minutes| minutes % bar == 0);
        let by_the_day = coded
            || says(&["previous_high", "previous_low"])
            || self.day_trade
            || self.operands().any(|o| matches!(o, Operand::PreviousHigh | Operand::PreviousLow));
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
        let [opens, highs, lows, closes, volumes] = columns(series);
        let clock = session::of(series, timeframe, self.session);
        let mut signs = vec![0; series.len()];
        if let Some(p) = self.pullback {
            let (minutes, mut vwap) = (timeframe.duration().num_minutes() as i32, vec![0.0; series.len()]);
            let (sides, bias) = (p.sides as i32, p.bias as i32);
            vwap_pullback(
                &opens,
                &highs,
                &lows,
                &closes,
                &volumes,
                &clock.days,
                minutes,
                sides,
                bias,
                p.target_r,
                can_short,
                &mut vwap,
                &mut signs,
            );
            return signs.into_iter().map(Stance::from_sign).collect();
        }
        let t = self.table();
        rules(
            &opens,
            &highs,
            &lows,
            &closes,
            &volumes,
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
        Rules { name: "GlowVwap pullback".into(), pullback: Some(Pullback::default()), ..Rules::default() },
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
            pullback: None,
            code: None,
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
        // Nothing goes short where that is off, and nothing opens too late to be closed.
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

    /// Back in the block and out again on the right side of the VWAP.
    fn blocks() -> Rules {
        Rules {
            name: "Order block and anchored VWAP".into(),
            open_long: [
                when(Low, Below, BuyBlockTop { period: 20 }),
                when(Close, Above, BuyBlockTop { period: 20 }),
                when(Close, Above, VwapFromLow { period: 50 }),
            ]
            .concat(),
            close_long: [when(Close, Below, BuyBlockBottom { period: 20 }), when(Close, Below, VwapFromLow { period: 50 })].concat(),
            open_short: [
                when(High, Above, SellBlockBottom { period: 20 }),
                when(Close, Below, SellBlockBottom { period: 20 }),
                when(Close, Below, VwapFromHigh { period: 50 }),
            ]
            .concat(),
            close_short: [when(Close, Above, SellBlockTop { period: 20 }), when(Close, Above, VwapFromHigh { period: 50 })].concat(),
            ..Rules::default()
        }
    }

    /// Open, high, low, close and volume.
    fn bars(rows: &[[f64; 5]]) -> Series {
        let bar = |(i, r): (usize, &[f64; 5])| {
            Candle::new(crate::market::fixtures::day(i as i64), r[0], r[1], r[2], r[3]).unwrap().with_volume(r[4])
        };
        Series::new(rows.iter().enumerate().map(bar).collect())
    }

    #[test]
    fn an_anchored_vwap_starts_at_the_turn_and_weighs_by_volume() {
        // Typical prices 20, 10, 13 and 16. The low is the second bar until it is more than three bars back.
        let rows = |v: [f64; 4]| {
            bars(&[
                [20.0, 21.0, 19.0, 20.0, v[0]],
                [10.0, 11.0, 9.0, 10.0, v[1]],
                [13.0, 14.0, 12.0, 13.0, v[2]],
                [16.0, 17.0, 15.0, 16.0, v[3]],
            ])
        };
        let low = |v| VwapFromLow { period: 3 }.values(&rows(v), Session::NewYork);
        assert_eq!(low([5.0, 1.0, 2.0, 3.0]), [None, None, Some(12.0), Some(14.0)]);
        // Without volume each bar counts the same.
        assert_eq!(low([0.0; 4]), [None, None, Some(11.5), Some(13.0)]);
        // The highest of the last three is the first bar, and then the last one.
        assert_eq!(VwapFromHigh { period: 3 }.values(&rows([1.0; 4]), Session::NewYork)[2..], [Some(43.0 / 3.0), Some(16.0)]);
    }

    #[test]
    fn an_order_block_counts_after_the_break_until_a_close_through_it() {
        let series = bars(&[
            [10.0, 11.0, 9.0, 10.5, 0.0],
            [10.5, 10.8, 9.5, 10.0, 0.0], // the last falling one
            [10.0, 10.9, 9.9, 10.7, 0.0],
            [10.7, 13.0, 10.6, 12.5, 0.0], // closes above the three before
            [12.5, 12.6, 10.4, 11.0, 0.0], // back in it
            [11.0, 11.1, 9.0, 9.2, 0.0],   // closes through it
            [9.2, 9.8, 9.1, 9.5, 0.0],
        ]);
        let of = |o: Operand| o.values(&series, Session::NewYork);
        assert_eq!(of(BuyBlockTop { period: 3 }), [None, None, None, None, Some(10.8), Some(10.8), None]);
        assert_eq!(of(BuyBlockBottom { period: 3 }), [None, None, None, None, Some(9.5), Some(9.5), None]);
        // The fall broke the lows, after the rise of the fourth bar.
        assert_eq!(of(SellBlockTop { period: 3 }), [None, None, None, None, None, None, Some(13.0)]);
        assert_eq!(of(SellBlockBottom { period: 3 })[6], Some(10.6));
    }

    #[test]
    fn the_order_block_strategy_buys_the_return_and_leaves_below_the_block() {
        let mut rows = vec![[100.0, 101.0, 99.0, 100.0, 1.0]; 50];
        rows.extend([
            [100.0, 100.5, 98.0, 99.0, 1.0],   // the block, 98 to 100.5
            [99.0, 106.0, 99.0, 105.0, 1.0],   // the break
            [105.0, 107.0, 104.0, 106.0, 1.0], // stays above it
            [106.0, 106.0, 100.0, 105.0, 1.0], // dips in and closes above
            [105.0, 106.0, 104.0, 105.5, 1.0],
            [105.0, 105.0, 96.0, 97.0, 1.0], // through it
        ]);
        let stances = blocks().stances(&bars(&rows), Timeframe::D1, false);
        assert_eq!(turns(&stances), [(53, Long), (55, Flat)]);
    }

    /// Two days of 15-minute bars. The first is level, and the second is given as open, high, low and close.
    fn pullback_day(second: &[[f64; 4]]) -> Series {
        let start = |day| chrono::NaiveDate::from_ymd_opt(2026, 7, day).unwrap().and_hms_opt(13, 30, 0).unwrap();
        let level = [[100.0, 100.5, 99.5, 100.0]; 26];
        let day = |date, rows: &[[f64; 4]]| -> Vec<Candle> {
            let at = |i: usize| start(date) + chrono::TimeDelta::minutes(15 * i as i64);
            rows.iter().enumerate().map(|(i, r)| Candle::new(at(i), r[0], r[1], r[2], r[3]).unwrap().with_volume(1.0)).collect()
        };
        Series::new([day(1, &level), day(2, second)].concat())
    }

    #[test]
    fn a_vwap_pullback_buys_the_dip_and_leaves_as_its_author_says() {
        let rise = [
            [100.0, 100.6, 99.8, 100.5],
            [100.5, 101.2, 100.4, 101.0],
            [101.0, 101.7, 100.9, 101.5],
            [101.5, 102.2, 101.4, 102.0],
            [102.0, 102.7, 101.9, 102.5],
            [102.5, 102.6, 101.9, 102.0],
            [101.6, 102.2, 101.3, 102.0], // dips to the VWAP and closes above it
        ];
        let glow = presets().pop().unwrap();
        let held = |rules: &Rules, after: &[[f64; 4]]| {
            let all = [rise.as_slice(), after].concat();
            turns(&rules.stances(&pullback_day(&all), Timeframe::M15, true)).into_iter().map(|(i, s)| (i - 26, s)).collect::<Vec<_>>()
        };
        let calm = [102.0, 102.4, 101.8, 102.2];
        assert_eq!(held(&glow, &[calm, calm]), [(6, Long)]);
        // The VWAP is 101.54 and the band 0.69 wide, so the risk is 1.15: 2R is at 104.30 and 1R at 103.15.
        let up = |close: f64| [102.2, close + 0.1, 102.0, close];
        assert_eq!(held(&glow, &[calm, up(104.0), up(104.2), up(104.5)]), [(6, Long), (10, Flat)]);
        let nearer = Rules { pullback: Some(Pullback { target_r: 1.0, ..Pullback::default() }), ..glow.clone() };
        assert_eq!(held(&nearer, &[calm, up(104.0)]), [(6, Long), (8, Flat)]);
        // After a gain of 1R it goes no lower than where it was bought, at 102.
        assert_eq!(held(&glow, &[calm, up(104.0), [102.2, 102.3, 101.8, 101.9]]), [(6, Long), (9, Flat)]);
        assert_eq!(held(&glow, &[calm, [102.0, 102.1, 101.8, 101.9]]), [(6, Long)]);
        assert_eq!(held(&glow, &[calm, [102.0, 102.1, 99.0, 99.2]]), [(6, Long), (8, Flat)]);
        let shorts = Rules { pullback: Some(Pullback { sides: Sides::Short, ..Pullback::default() }), ..glow.clone() };
        assert_eq!(held(&shorts, &[calm]), []);
        // Nothing is held into the next day but for its first candle, and the line breaks there.
        let days = glow.days_vwap(&pullback_day(&rise)).unwrap();
        assert_eq!((days[25].is_some(), days[26], days[27].is_some()), (true, None, true));
        assert!(glow.fits(Timeframe::M30, AssetClass::Stock).is_ok() && glow.fits(Timeframe::H1, AssetClass::Stock).is_err());
    }

    #[test]
    fn a_later_candle_changes_no_order_block_or_vwap() {
        let (all, rules) = (wave(400), blocks());
        let full = rules.stances(&all, Timeframe::D1, true);
        for n in [51, 120, 233, 399] {
            assert_eq!(rules.stances(&Series::new(all.candles()[..n].to_vec()), Timeframe::D1, true), full[..n]);
        }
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
        let london = presets().into_iter().find(|p| p.session == Session::London).unwrap();
        assert!(london.fits(Timeframe::M15, forex).is_ok() && london.fits(Timeframe::M15, stock).is_err());
        assert_eq!(orb.warm_up(), 2);
    }

    #[test]
    fn the_ready_made_ones_make_sense() {
        assert_eq!(presets().len(), 10);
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
            Rules { pullback: Some(Pullback::default()), ..simple() },
            Rules { pullback: Some(Pullback { target_r: 0.0, ..Pullback::default() }), name: "P".into(), ..Rules::default() },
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
        assert_eq!((plan.rsi_period(), plan.name(), plan.sentences(true).len()), (14, "Rich", 6));
        assert_eq!(plan.sentences(true)[0], "Go long when EMA(5) is above SMA(20) and RSI(14) is below 70");
    }

    #[test]
    fn a_condition_reads_as_a_sentence() {
        assert_eq!(rich().open_long[0].to_string(), "EMA(5) is above SMA(20)");
        assert_eq!(rich().close_long[0].to_string(), "close crosses below lowest low of the last 10 bars");
    }
}
