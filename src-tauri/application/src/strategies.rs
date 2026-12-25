//! Strategies of the user's own: having Claude draft one, and taking one to MetaTrader. They are kept in the settings.

use crate::{AppError, Desk, ports::Draft};
use signaldesk_domain::{DomainError, rules::Rules};
use std::path::PathBuf;

const LONGEST_WISH: usize = 4000;

impl Desk {
    /// Nothing is saved: the user tests the draft and decides.
    pub fn draft_strategy(&self, wish: &str, current: Option<&Rules>) -> Result<Draft, AppError> {
        if current.is_some_and(|c| c.pullback.is_some()) {
            return Err(DomainError::Unfit("Claude can't change this strategy: change its settings yourself, or start a new one").into());
        }
        let settings = self.settings()?;
        let wish: String = wish.trim().chars().take(LONGEST_WISH).collect();
        let mut draft = self.claude.draft(&self.credential()?, &settings.model, &wish, current)?;
        // Claude tends to rename what it changes, but the name is the user's. A new strategy may not have one yet.
        if let Some(current) = current.filter(|c| !c.name.trim().is_empty()) {
            draft.rules.name.clone_from(&current.name);
        }
        draft.rules.validate()?;
        Ok(draft)
    }

    pub fn export_mql5(&self, rules: &Rules) -> Result<PathBuf, AppError> {
        rules.validate()?;
        Ok(self.exporter.mql5(rules)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Tested,
        fakes::{World, buy_and_stop, desk},
    };
    use signaldesk_domain::market::{Symbol, Timeframe};

    #[test]
    fn a_draft_needs_a_sign_in_and_has_to_make_sense() {
        let (desk, world) = desk(World::sample());
        world.will_draft(buy_and_stop());
        assert_eq!(desk.draft_strategy("buy dips", None), Err(AppError::SignedOut));
        desk.sign_in(&mut |_| {}).unwrap();
        assert_eq!(desk.draft_strategy("  buy dips  ", None).unwrap().rules, buy_and_stop());
        assert_eq!(world.questions(), ["buy dips"]);
        // Drafting saves nothing.
        assert!(desk.settings().unwrap().strategies.is_empty());
        world.will_draft(Rules { open_long: vec![], ..buy_and_stop() });
        assert!(desk.draft_strategy("nothing", None).is_err());
    }

    #[test]
    fn a_changed_strategy_keeps_the_name_the_user_gave_it() {
        let (desk, world) = desk(World::sample());
        desk.sign_in(&mut |_| {}).unwrap();
        world.will_draft(Rules { stop_pct: 2.0, ..buy_and_stop() });
        let named = |name: &str| Rules { name: name.into(), ..buy_and_stop() };
        let changed = desk.draft_strategy("tighter stop", Some(&named("Mine"))).unwrap().rules;
        assert_eq!(changed, Rules { stop_pct: 2.0, ..named("Mine") });
        assert_eq!(desk.draft_strategy("name it", Some(&named(" "))).unwrap().rules.name, buy_and_stop().name);
    }

    #[test]
    fn a_strategy_decides_only_for_the_instruments_that_follow_it() {
        let (desk, _) = desk(World::sample());
        let [first, second] = ["AAPL", "MSFT"].map(|s| Symbol::new(s).unwrap());
        let before = desk.chart(&first, Timeframe::D1).unwrap();
        let mut settings = desk.settings().unwrap();
        settings.strategies.push(buy_and_stop());
        settings.instruments[0].strategy = Some(buy_and_stop().name);
        desk.save_settings(&settings).unwrap();
        let after = desk.chart(&first, Timeframe::D1).unwrap();
        assert_eq!(after.strategy, "Buy and stop");
        assert_ne!(after.marks, before.marks);
        assert_eq!(desk.chart(&second, Timeframe::D1).unwrap().strategy, before.strategy);
        let own = desk.backtest(&first, Timeframe::D1, None, Tested::Followed).unwrap();
        assert_eq!(own.report.stats, after.backtest);
        assert_ne!(own, desk.backtest(&second, Timeframe::D1, None, Tested::Followed).unwrap());
        // A draft can be tried on an instrument that follows something else.
        assert_eq!(own, desk.backtest(&second, Timeframe::D1, None, Tested::Own(&buy_and_stop())).unwrap());
        // And the built-in rule on one that no longer follows it.
        assert_eq!(desk.backtest(&first, Timeframe::D1, None, Tested::BuiltIn).unwrap().strategy, before.strategy);
    }

    #[test]
    fn only_a_strategy_that_makes_sense_is_exported() {
        let (desk, _) = desk(World::sample());
        assert_eq!(desk.export_mql5(&buy_and_stop()).unwrap(), PathBuf::from("Buy and stop.mq5"));
        assert!(desk.export_mql5(&Rules::default()).is_err());
    }
}
