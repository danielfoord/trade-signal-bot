//! Instruments, timeframes and candles.

use crate::DomainError;
use chrono::{NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A ticker or pair, such as `AAPL` or `EUR/USD`. It ends up in file names, so only a safe alphabet gets in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Symbol(String);

impl Symbol {
    pub fn new(text: impl Into<String>) -> Result<Self, DomainError> {
        let text = text.into().trim().to_uppercase();
        let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-');
        let ok = (1..=20).contains(&text.len()) && text.chars().all(allowed) && text.chars().any(|c| c.is_ascii_alphanumeric());
        if ok && !text.starts_with(['.', '-', '/']) { Ok(Self(text)) } else { Err(DomainError::InvalidSymbol(text)) }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Symbol {
    type Error = DomainError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Symbol> for String {
    fn from(value: Symbol) -> Self {
        value.0
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetClass {
    Stock,
    Forex,
    Commodity,
}

impl AssetClass {
    /// Whether an instrument of this class goes short when the user hasn't said.
    fn shorts_by_default(self) -> bool {
        self != Self::Stock
    }

    /// Roughly how long a session trades.
    fn hours_per_day(self) -> f64 {
        match self {
            Self::Stock => 6.5,
            Self::Forex | Self::Commodity => 24.0,
        }
    }
}

/// What it costs to trade, in hundredths of a percent.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Costs {
    /// Spread, commission and slippage, per side.
    pub cost_bps: f64,
    /// Per trading day that a position is open.
    #[serde(default)]
    pub financing_bps: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instrument {
    pub symbol: Symbol,
    pub class: AssetClass,
    /// The name of the user's strategy it follows. None is the built-in rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<String>,
    /// Whether it may go short. None is the usual for its class: not for stocks, and yes for the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<bool>,
    #[serde(flatten)]
    pub costs: Costs,
}

impl Instrument {
    pub fn can_short(&self) -> bool {
        self.short.unwrap_or_else(|| self.class.shorts_by_default())
    }
}

/// The length of a candle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Timeframe {
    #[serde(rename = "1min")]
    M1,
    #[serde(rename = "5min")]
    M5,
    #[serde(rename = "15min")]
    M15,
    #[serde(rename = "30min")]
    M30,
    #[serde(rename = "1h")]
    H1,
    #[serde(rename = "4h")]
    H4,
    #[serde(rename = "1day")]
    D1,
    #[serde(rename = "1week")]
    W1,
}

impl Timeframe {
    pub const ALL: [Self; 8] = [Self::M1, Self::M5, Self::M15, Self::M30, Self::H1, Self::H4, Self::D1, Self::W1];

    pub fn name(self) -> &'static str {
        match self {
            Self::M1 => "1min",
            Self::M5 => "5min",
            Self::M15 => "15min",
            Self::M30 => "30min",
            Self::H1 => "1h",
            Self::H4 => "4h",
            Self::D1 => "1day",
            Self::W1 => "1week",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.name() == text)
    }

    pub fn duration(self) -> TimeDelta {
        match self {
            Self::M1 => TimeDelta::minutes(1),
            Self::M5 => TimeDelta::minutes(5),
            Self::M15 => TimeDelta::minutes(15),
            Self::M30 => TimeDelta::minutes(30),
            Self::H1 => TimeDelta::hours(1),
            Self::H4 => TimeDelta::hours(4),
            Self::D1 => TimeDelta::days(1),
            Self::W1 => TimeDelta::weeks(1),
        }
    }

    /// Roughly how many candles a trading day has, for financing and the Sharpe ratio.
    pub fn bars_per_day(self, class: AssetClass) -> f64 {
        match self {
            Self::D1 => 1.0,
            Self::W1 => 0.2,
            _ => class.hours_per_day() * 60.0 / self.duration().num_minutes() as f64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Candle {
    /// When the candle opened, UTC.
    pub time: NaiveDateTime,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    /// Shown on the chart, never used by the rule. Zero where the market reports none, as forex does.
    #[serde(default)]
    pub volume: f64,
}

impl Candle {
    pub fn new(time: NaiveDateTime, open: f64, high: f64, low: f64, close: f64) -> Result<Self, DomainError> {
        let prices = [open, high, low, close];
        if !prices.iter().all(|p| p.is_finite() && *p > 0.0) {
            return Err(DomainError::InvalidCandle(format!("{time}: prices must be positive")));
        }
        if high < open.max(close).max(low) || low > open.min(close) {
            return Err(DomainError::InvalidCandle(format!("{time}: high and low don't hold open and close")));
        }
        Ok(Self { time, open, high, low, close, volume: 0.0 })
    }

    /// A figure that makes no sense counts as none reported.
    pub fn with_volume(mut self, volume: f64) -> Self {
        self.volume = if volume.is_finite() && volume > 0.0 { volume } else { 0.0 };
        self
    }

    /// Whether the candle had closed by `now`. One still forming must never reach the rule.
    pub fn is_closed(&self, timeframe: Timeframe, now: NaiveDateTime) -> bool {
        self.time + timeframe.duration() <= now
    }
}

/// Candles in order of time, each time only once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Series(Vec<Candle>);

impl Series {
    pub fn new(mut candles: Vec<Candle>) -> Self {
        candles.sort_by_key(|c| c.time);
        candles.dedup_by_key(|c| c.time);
        Self(candles)
    }

    /// Only those that had closed by `now`.
    pub fn closed(self, timeframe: Timeframe, now: NaiveDateTime) -> Self {
        Self(self.0.into_iter().filter(|c| c.is_closed(timeframe, now)).collect())
    }

    pub fn candles(&self) -> &[Candle] {
        &self.0
    }

    pub fn closes(&self) -> Vec<f64> {
        self.0.iter().map(|c| c.close).collect()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn last(&self) -> Option<&Candle> {
        self.0.last()
    }

    pub fn index_of(&self, time: NaiveDateTime) -> Option<usize> {
        self.0.binary_search_by_key(&time, |c| c.time).ok()
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;
    use chrono::NaiveDate;

    pub fn day(n: i64) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2024, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap() + TimeDelta::days(n)
    }

    /// One daily candle per close, opening where the last one closed.
    pub fn series(closes: &[f64]) -> Series {
        let mut open = closes.first().copied().unwrap_or(1.0);
        Series::new(
            closes
                .iter()
                .enumerate()
                .map(|(i, &close)| {
                    let candle = Candle::new(day(i as i64), open, open.max(close) + 0.5, open.min(close) - 0.5, close).unwrap();
                    open = close;
                    candle
                })
                .collect(),
        )
    }

    /// A wave with a slow drift: it crosses its averages many times.
    pub fn wave(n: usize) -> Series {
        series(&(0..n).map(|i| 100.0 + 12.0 * (i as f64 / 17.0).sin() + i as f64 * 0.02 + 2.0 * (i as f64 / 3.0).sin()).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::{fixtures::*, *};

    #[test]
    fn symbols_are_tidied_and_unsafe_ones_refused() {
        assert_eq!(Symbol::new(" eur/usd ").unwrap().as_str(), "EUR/USD");
        for bad in ["", "..", "../etc", "-x", "A B", "A\\B", "ABCDEFGHIJKLMNOPQRSTU"] {
            assert!(Symbol::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_candle_holds_its_prices() {
        assert!(Candle::new(day(0), 2.0, 3.0, 1.0, 2.5).is_ok());
        for (o, h, l, c) in [(0.0, 1.0, 0.0, 1.0), (2.0, 1.5, 1.0, 1.2), (2.0, 3.0, 2.5, 2.8), (f64::NAN, 3.0, 1.0, 2.0)] {
            assert!(Candle::new(day(0), o, h, l, c).is_err());
        }
    }

    #[test]
    fn a_series_is_ordered_unique_and_drops_the_forming_candle() {
        let mut candles = series(&[1.0, 2.0, 3.0]).candles().to_vec();
        candles.reverse();
        candles.push(candles[0]);
        let s = Series::new(candles);
        assert_eq!(s.len(), 3);
        assert_eq!(s.index_of(day(1)), Some(1));
        assert_eq!(s.clone().closed(Timeframe::D1, day(2)).len(), 2);
        assert_eq!(s.closed(Timeframe::D1, day(3)).len(), 3);
    }

    #[test]
    fn timeframes_round_trip_their_names() {
        for t in Timeframe::ALL {
            assert_eq!(Timeframe::parse(t.name()), Some(t));
        }
        assert_eq!(Timeframe::parse("2h"), None);
        assert_eq!(Timeframe::H1.bars_per_day(AssetClass::Forex), 24.0);
        assert_eq!(Timeframe::W1.bars_per_day(AssetClass::Stock), 0.2);
    }

    #[test]
    fn the_user_decides_what_goes_short_and_the_class_does_until_then() {
        let instrument =
            |class, short| Instrument { symbol: Symbol::new("X").unwrap(), class, strategy: None, short, costs: Costs::default() };
        for (class, usual) in [(AssetClass::Stock, false), (AssetClass::Forex, true), (AssetClass::Commodity, true)] {
            assert_eq!(instrument(class, None).can_short(), usual);
            assert!(instrument(class, Some(true)).can_short());
            assert!(!instrument(class, Some(false)).can_short());
        }
    }
}
