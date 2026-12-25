//! What the user chooses. Secrets are not settings: they are kept apart.

use crate::{
    DomainError,
    calendar::NewsGuard,
    market::{AssetClass, Costs, Instrument, Symbol, Timeframe},
    rotation::Rotation,
    rules::Rules,
    strategy::{Plan, Strategy},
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
    /// The numbers of the built-in rule.
    pub strategy: Strategy,
    pub rotation: Rotation,
    /// The user's own.
    pub strategies: Vec<Rules>,
    pub instruments: Vec<Instrument>,
}

impl Default for Settings {
    fn default() -> Self {
        let instrument = |symbol: &str, class, cost_bps, financing_bps| Instrument {
            symbol: Symbol::new(symbol).expect("a fixed symbol"),
            class,
            strategy: None,
            short: None,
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
            rotation: Rotation::default(),
            strategies: Vec::new(),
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
        self.rotation.validate()?;
        if self.model.trim().is_empty() {
            return fail("name a Claude model");
        }
        let mut names = HashSet::new();
        for rules in &self.strategies {
            rules.validate().map_err(|e| DomainError::InvalidSettings(format!("{}: {e}", rules.name)))?;
            if !names.insert(rules.name.as_str()) {
                return fail(&format!("two strategies are called {}", rules.name));
            }
        }
        let longest = self.strategies.iter().map(Rules::warm_up).fold(self.strategy.warm_up(), usize::max);
        if !(longest + 1..=5000).contains(&self.history) {
            return fail(&format!("the strategies need more than {longest} candles of history, and at most 5000 can be kept"));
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
            if let Some(name) = i.strategy.as_deref().filter(|name| !names.contains(name)) {
                return fail(&format!("{} follows {name}, which is not among the strategies", i.symbol));
            }
            if ![i.costs.cost_bps, i.costs.financing_bps].iter().all(|c| (0.0..=1000.0).contains(c)) {
                return fail(&format!("{}: costs run from 0 to 1000", i.symbol));
            }
        }
        Ok(())
    }

    /// The strategy an instrument follows.
    pub fn plan(&self, instrument: &Instrument) -> Plan<'_> {
        let own = instrument.strategy.as_ref().and_then(|name| self.strategies.iter().find(|s| s.name == *name));
        own.map_or(Plan::BuiltIn(&self.strategy), Plan::Own)
    }

    pub fn instrument(&self, symbol: &Symbol) -> Result<&Instrument, DomainError> {
        self.instruments.iter().find(|i| i.symbol == *symbol).ok_or_else(|| DomainError::UnknownInstrument(symbol.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_instrument_follows_its_own_strategy() {
        use crate::rules::{Comparison, Condition, Operand};
        let above = Condition { left: Operand::Close, is: Comparison::Above, right: Operand::Sma { period: 200 } };
        let rules = Rules { name: "Long run".into(), open_long: vec![above], stop_pct: 5.0, ..Rules::default() };
        let mut settings = Settings { strategies: vec![rules.clone()], ..Settings::default() };
        settings.instruments[0].strategy = Some("Long run".into());
        assert_eq!(settings.validate(), Ok(()));
        assert_eq!(settings.plan(&settings.instruments[0]), Plan::Own(&rules));
        assert_eq!(settings.plan(&settings.instruments[1]), Plan::BuiltIn(&settings.strategy));
        let mut unknown = settings.clone();
        unknown.instruments[1].strategy = Some("Gone".into());
        let twice = Settings { strategies: vec![rules.clone(), rules.clone()], ..settings.clone() };
        let bad = Settings { strategies: vec![Rules { stop_pct: 0.0, ..rules }], ..settings.clone() };
        for bad in [unknown, twice, bad, Settings { history: 200, ..settings }] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }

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
