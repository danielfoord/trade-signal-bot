use anyhow::{Context, Result, ensure};
use chrono::TimeDelta;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub model: String,
    pub interval: Interval,
    pub history: usize,
    pub strategy: Strategy,
    #[serde(rename = "instrument")]
    pub instruments: Vec<Instrument>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Strategy {
    pub fast: usize,
    pub slow: usize,
    pub rsi_period: usize,
    pub rsi_max_long: f64,
    pub rsi_min_short: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Instrument {
    pub symbol: String,
    pub market: Market,
    pub cost_bps: f64,
    pub financing_bps: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Market {
    Stock,
    Forex,
    Commodity,
}

impl Market {
    /// Stocks are long-only; forex and commodities may also go short.
    pub fn can_short(self) -> bool {
        self != Market::Stock
    }

    /// Approximate trading hours in a session.
    fn hours_per_day(self) -> f64 {
        match self {
            Market::Stock => 6.5,
            Market::Forex | Market::Commodity => 24.0,
        }
    }
}

/// Candle length: the timeframe the rule trades on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ValueEnum)]
pub enum Interval {
    #[serde(rename = "15min")]
    #[value(name = "15min")]
    Min15,
    #[serde(rename = "1h")]
    #[value(name = "1h")]
    Hour1,
    #[serde(rename = "4h")]
    #[value(name = "4h")]
    Hour4,
    #[serde(rename = "1day")]
    #[value(name = "1day")]
    Day,
    #[serde(rename = "1week")]
    #[value(name = "1week")]
    Week,
}

impl Interval {
    /// Also the Twelve Data name.
    pub fn name(self) -> &'static str {
        match self {
            Interval::Min15 => "15min",
            Interval::Hour1 => "1h",
            Interval::Hour4 => "4h",
            Interval::Day => "1day",
            Interval::Week => "1week",
        }
    }

    pub fn duration(self) -> TimeDelta {
        match self {
            Interval::Min15 => TimeDelta::minutes(15),
            Interval::Hour1 => TimeDelta::hours(1),
            Interval::Hour4 => TimeDelta::hours(4),
            Interval::Day => TimeDelta::days(1),
            Interval::Week => TimeDelta::weeks(1),
        }
    }

    /// Approximate bars per trading day, used for financing and the Sharpe ratio.
    pub fn bars_per_day(self, market: Market) -> f64 {
        match self {
            Interval::Day => 1.0,
            Interval::Week => 0.2,
            _ => market.hours_per_day() * 60.0 / self.duration().num_minutes() as f64,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text =
            fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let cfg: Config = toml::from_str(&text)?;
        let s = cfg.strategy;
        ensure!(s.fast > 0 && s.fast < s.slow, "need 0 < fast < slow");
        ensure!(s.rsi_period > 0, "rsi_period must be positive");
        ensure!((1..=5000).contains(&cfg.history), "history must be 1-5000");
        Ok(cfg)
    }
}
