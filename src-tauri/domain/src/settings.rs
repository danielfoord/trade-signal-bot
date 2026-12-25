//! What the user chooses. Secrets are not settings: they are kept apart.

use crate::{
    DomainError,
    calendar::NewsGuard,
    market::{AssetClass, Costs, Instrument, Symbol, Timeframe},
    strategy::Strategy,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// The Claude model that reviews signals and draws.
    pub model: String,
    pub timeframe: Timeframe,
    /// Candles to download.
    pub history: usize,
    /// Look again after each candle closes, while the app is open.
    pub auto_run: bool,
    /// Tell the desktop about a buy or a sell.
    pub notify: bool,
    /// Show made-up prices, to try the app without keys. Nothing is journalled.
    pub sample_data: bool,
    /// Blackouts around scheduled news.
    pub news_guard: NewsGuard,
    /// Let Claude read the news before it reviews a new position.
    pub news_in_review: bool,
    pub strategy: Strategy,
    pub instruments: Vec<Instrument>,
}

impl Default for Settings {
    fn default() -> Self {
        let instrument = |symbol: &str, class, cost_bps, financing_bps| Instrument {
            symbol: Symbol::new(symbol).expect("a fixed symbol"),
            class,
            costs: Costs { cost_bps, financing_bps },
        };
        Self {
            model: "claude-sonnet-5-6".into(),
            timeframe: Timeframe::D1,
            history: 1500,
            auto_run: false,
            notify: true,
            sample_data: false,
            news_guard: NewsGuard::default(),
            news_in_review: true,
            strategy: Strategy::default(),
            instruments: vec![
                instrument("AAPL", AssetClass::Stock, 10.0, 0.0),
                instrument("MSFT", AssetClass::Stock, 10.0, 0.0),
                instrument("EUR/USD", AssetClass::Forex, 1.5, 0.8),
                instrument("XAU/USD", AssetClass::Commodity, 3.0, 1.5),
            ],
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), DomainError> {
        let fail = |why: &str| Err(DomainError::InvalidSettings(why.into()));
        self.strategy.validate()?;
        if self.model.trim().is_empty() {
            return fail("name a Claude model");
        }
        if !(self.strategy.warm_up() + 1..=5000).contains(&self.history) {
            return fail("history must be longer than the slow average and at most 5000");
        }
        if self.news_guard.minutes_before > 1440 || self.news_guard.minutes_after > 1440 {
            return fail("a blackout reaches at most a day either side");
        }
        if self.instruments.len() > 50 {
            return fail("the watchlist holds at most 50");
        }
        let mut seen = HashSet::new();
        for i in &self.instruments {
            if !seen.insert(&i.symbol) {
                return fail(&format!("{} is listed twice", i.symbol));
            }
            if ![i.costs.cost_bps, i.costs.financing_bps].iter().all(|c| (0.0..=1000.0).contains(c)) {
                return fail(&format!("{}: costs run from 0 to 1000", i.symbol));
            }
        }
        Ok(())
    }

    pub fn instrument(&self, symbol: &Symbol) -> Result<&Instrument, DomainError> {
        self.instruments.iter().find(|i| i.symbol == *symbol).ok_or_else(|| DomainError::UnknownInstrument(symbol.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_hold_and_nonsense_does_not() {
        let good = Settings::default();
        assert!(good.validate().is_ok());
        assert!(good.instrument(&Symbol::new("aapl").unwrap()).is_ok());
        assert!(good.instrument(&Symbol::new("TSLA").unwrap()).is_err());
        let mut twice = good.clone();
        twice.instruments.push(twice.instruments[0].clone());
        let mut dear = good.clone();
        dear.instruments[0].costs.cost_bps = -1.0;
        let many = Settings {
            instruments: (0..51)
                .map(|i| Instrument { symbol: Symbol::new(format!("S{i}")).unwrap(), ..good.instruments[0].clone() })
                .collect(),
            ..good.clone()
        };
        let slow = Strategy { slow: 0, ..good.strategy };
        for bad in [
            Settings { model: " ".into(), ..good.clone() },
            Settings { history: 50, ..good.clone() },
            Settings { history: 5001, ..good.clone() },
            Settings { strategy: slow, ..good.clone() },
            twice,
            dear,
            many,
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }
}
