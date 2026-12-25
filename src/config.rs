use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub model: String,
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

    pub fn bars_per_year(self) -> f64 {
        252.0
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
