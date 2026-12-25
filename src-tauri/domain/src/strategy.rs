//! What decides the position: the built-in rule, which is the direction of two moving averages with an RSI filter on
//! new positions, or rules of the user's own.

use crate::{
    DomainError,
    code::Run,
    indicators,
    market::{AssetClass, Series, Timeframe},
    portable::ma_crossover::ma_crossover,
    rules::{Operand, Rules},
    session::Session,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Strategy {
    pub fast: usize,
    pub slow: usize,
    pub rsi_period: usize,
    /// No new long above this RSI.
    pub rsi_max_long: f64,
    /// No new short below this RSI.
    pub rsi_min_short: f64,
}

impl Default for Strategy {
    fn default() -> Self {
        Self { fast: 20, slow: 50, rsi_period: 14, rsi_max_long: 70.0, rsi_min_short: 30.0 }
    }
}

impl Strategy {
    pub fn validate(&self) -> Result<(), DomainError> {
        let fail = |why| Err(DomainError::InvalidStrategy(why));
        if self.fast == 0 || self.fast >= self.slow {
            return fail("the fast average must be shorter than the slow one, and at least 1");
        }
        if self.slow > 1000 {
            return fail("the slow average is at most 1000 candles");
        }
        if !(1..=1000).contains(&self.rsi_period) {
            return fail("the RSI period must be 1 to 1000");
        }
        if ![self.rsi_max_long, self.rsi_min_short].iter().all(|v| (0.0..=100.0).contains(v)) {
            return fail("RSI limits run from 0 to 100");
        }
        Ok(())
    }

    /// The candles needed before the rule can say anything.
    pub fn warm_up(&self) -> usize {
        self.slow.max(self.rsi_period + 1)
    }

    /// The position to hold, decided at each candle's close.
    pub fn stances(&self, series: &Series, can_short: bool) -> Vec<Stance> {
        let closes = series.closes();
        let mut signs = vec![0; closes.len()];
        ma_crossover(&closes, self.fast, self.slow, self.rsi_period, self.rsi_max_long, self.rsi_min_short, can_short, &mut signs);
        signs.into_iter().map(Stance::from_sign).collect()
    }
}

/// The strategy an instrument follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plan<'a> {
    BuiltIn(&'a Strategy),
    Own(&'a Rules),
    /// One written in code, with what its code decided on the candles it is asked about.
    Ran(&'a Rules, &'a Run),
}

impl<'a> From<&'a Strategy> for Plan<'a> {
    fn from(strategy: &'a Strategy) -> Self {
        Self::BuiltIn(strategy)
    }
}

impl<'a> From<&'a Rules> for Plan<'a> {
    fn from(rules: &'a Rules) -> Self {
        Self::Own(rules)
    }
}

/// An indicator of a strategy, for the chart. None where it isn't ready yet.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub name: String,
    pub values: Vec<Option<f64>>,
}

impl<'a> Plan<'a> {
    /// Its rules, if it is written in code: that has to be run before the plan can say anything.
    pub fn code(&self) -> Option<&'a Rules> {
        match self {
            Self::Own(rules) if rules.code.is_some() => Some(rules),
            _ => None,
        }
    }

    /// The same plan, with what its code decided if it has any.
    pub fn after(self, run: Option<&'a Run>) -> Self {
        match (self.code(), run) {
            (Some(rules), Some(run)) => Self::Ran(rules, run),
            _ => self,
        }
    }
}

impl Plan<'_> {
    pub fn name(&self) -> &str {
        match self {
            Self::BuiltIn(_) => "Built-in trend rule",
            Self::Own(rules) | Self::Ran(rules, _) => &rules.name,
        }
    }

    /// What it does with an instrument that may go short or not, a sentence for each part.
    pub fn sentences(&self, can_short: bool) -> Vec<String> {
        match self {
            Self::BuiltIn(s) => {
                let otherwise = if can_short { "short" } else { "flat" };
                let no_short = if can_short { format!(", no new short below {}", s.rsi_min_short) } else { String::new() };
                vec![
                    format!("Long while SMA({}) is above SMA({}), otherwise {otherwise}", s.fast, s.slow),
                    format!("No new long above RSI({}) {}{no_short}", s.rsi_period, s.rsi_max_long),
                ]
            }
            Self::Own(rules) | Self::Ran(rules, _) => {
                let mut said = rules.sentences();
                if !can_short && rules.goes_short() {
                    said.push("Shorts are off for this instrument. Settings can turn them on".into());
                }
                said
            }
        }
    }

    pub fn warm_up(&self) -> usize {
        match self {
            Self::BuiltIn(strategy) => strategy.warm_up(),
            Self::Own(rules) => rules.warm_up(),
            Self::Ran(_, run) => run.warm_up,
        }
    }

    /// Whether candles of this length, of such an instrument, can show what it looks at.
    pub fn fits(&self, timeframe: Timeframe, class: AssetClass) -> Result<(), DomainError> {
        match self {
            Self::BuiltIn(_) => Ok(()),
            Self::Own(rules) | Self::Ran(rules, _) => rules.fits(timeframe, class),
        }
    }

    /// What to know about its figures on these candles.
    pub fn caveat(&self, series: &Series) -> Option<&'static str> {
        let (Self::Own(rules) | Self::Ran(rules, _)) = self else { return None };
        (rules.weighs_by_volume() && series.candles().iter().all(|c| c.volume == 0.0))
            .then_some("There is no volume in this instrument's data, so every candle counts the same in its VWAP")
    }

    pub fn stances(&self, series: &Series, timeframe: Timeframe, can_short: bool) -> Vec<Stance> {
        match self {
            Self::BuiltIn(strategy) => strategy.stances(series, can_short),
            Self::Own(rules) => rules.stances(series, timeframe, can_short),
            Self::Ran(_, run) => run.stances.clone(),
        }
    }

    /// The indicators it uses that share the scale of the price.
    pub fn lines(&self, series: &Series) -> Vec<Line> {
        if let Self::Own(rules) = self
            && let Some(values) = rules.days_vwap(series)
        {
            return vec![Line { name: "Day's VWAP".into(), values }];
        }
        let operands = match self {
            Self::Ran(_, run) => return run.lines.clone(),
            Self::BuiltIn(s) => vec![Operand::Sma { period: s.fast }, Operand::Sma { period: s.slow }],
            Self::Own(rules) => rules.on_the_price(),
        };
        let session = if let Self::Own(rules) = self { rules.session } else { Session::default() };
        operands.into_iter().map(|o| Line { name: o.to_string(), values: o.values(series, session) }).collect()
    }

    pub fn rsi_period(&self) -> usize {
        match self {
            Self::BuiltIn(strategy) => strategy.rsi_period,
            Self::Own(rules) => rules.rsi_period().unwrap_or(14),
            Self::Ran(_, run) => run.rsi_period.unwrap_or(14),
        }
    }

    pub fn rsi(&self, series: &Series) -> Vec<Option<f64>> {
        indicators::rsi(&series.closes(), self.rsi_period())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stance {
    Long,
    Flat,
    Short,
}

impl Stance {
    pub(crate) fn from_sign(sign: i32) -> Self {
        match sign {
            1.. => Self::Long,
            0 => Self::Flat,
            _ => Self::Short,
        }
    }

    pub fn sign(self) -> f64 {
        match self {
            Self::Long => 1.0,
            Self::Flat => 0.0,
            Self::Short => -1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::fixtures::{series, wave};

    const P: Strategy = Strategy { fast: 5, slow: 20, rsi_period: 14, rsi_max_long: 70.0, rsi_min_short: 30.0 };

    #[test]
    fn a_later_candle_never_changes_an_earlier_stance() {
        let all = wave(300);
        let full = P.stances(&all, true);
        for n in [50, 137, 299] {
            let part = Series::new(all.candles()[..n].to_vec());
            assert_eq!(P.stances(&part, true), full[..n]);
        }
    }

    #[test]
    fn only_those_that_may_short_do() {
        let s = wave(500);
        assert!(P.stances(&s, true).contains(&Stance::Short));
        assert!(!P.stances(&s, false).contains(&Stance::Short));
    }

    #[test]
    fn it_says_when_shorts_are_off() {
        let plan = Plan::from(&P);
        assert_eq!(plan.sentences(true)[0], "Long while SMA(5) is above SMA(20), otherwise short");
        assert_eq!(plan.sentences(false), ["Long while SMA(5) is above SMA(20), otherwise flat", "No new long above RSI(14) 70"]);
        let breakout = &crate::rules::presets()[0];
        let own = Plan::from(breakout);
        assert_eq!(own.sentences(true), breakout.sentences());
        assert!(own.sentences(false).last().unwrap().starts_with("Shorts are off for this instrument"));
        let long_only = Rules { open_short: vec![], ..breakout.clone() };
        assert_eq!(Plan::from(&long_only).sentences(false), long_only.sentences());
        let glow = crate::rules::presets().into_iter().find(|p| p.pullback.is_some()).unwrap();
        assert_eq!(Plan::from(&glow).sentences(false).len(), glow.sentences().len() + 1);
    }

    #[test]
    fn a_stretched_market_opens_nothing() {
        let rising = series(&(1..80).map(f64::from).collect::<Vec<_>>());
        assert!(P.stances(&rising, true).iter().all(|s| *s == Stance::Flat));
        let loose = Strategy { rsi_max_long: 100.0, ..P };
        assert_eq!(loose.stances(&rising, true).last(), Some(&Stance::Long));
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(Strategy::default().validate().is_ok());
        assert_eq!(Strategy::default().warm_up(), 50);
        for bad in [
            Strategy { fast: 0, ..P },
            Strategy { fast: 20, ..P },
            Strategy { slow: 1001, ..P },
            Strategy { rsi_period: 0, ..P },
            Strategy { rsi_max_long: 101.0, ..P },
            Strategy { rsi_min_short: f64::NAN, ..P },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }
}
