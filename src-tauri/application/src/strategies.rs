//! Strategies of the user's own: having Claude draft one, and taking one to MetaTrader. They are kept in the settings.

use crate::{AppError, Desk, ports::Draft};
use signaldesk_domain::{
    DomainError,
    code::{self, Fault, Run},
    market::{Instrument, Series, Symbol, Timeframe},
    rules::Rules,
    strategy::Plan,
};
use std::path::PathBuf;

const LONGEST_WISH: usize = 4000;

/// Of 5 minutes, which is some days of them.
const TRIED_ON: usize = 1500;

/// The same strategy, written out as code.
fn as_code(rules: &Rules) -> Rules {
    Rules { name: rules.name.clone(), session: rules.session, code: Some(code::written(rules)), ..Rules::default() }
}

impl Desk {
    /// Nothing is saved: the user tests the draft and decides.
    pub fn draft_strategy(&self, wish: &str, current: Option<&Rules>) -> Result<Draft, AppError> {
        // The pullback has no conditions to change, so Claude gets its code.
        let coded = current.filter(|c| c.pullback.is_some()).map(as_code);
        let current = coded.as_ref().or(current);
        let settings = self.settings()?;
        let wish: String = wish.trim().chars().take(LONGEST_WISH).collect();
        let credential = self.credential()?;
        let mut draft = self.claude.draft(&credential, &settings.model, &wish, current, None)?;
        // Code that doesn't run goes back once, with what was wrong.
        if let Some(fault) = self.check_strategy(&draft.rules) {
            draft = self.claude.draft(&credential, &settings.model, &wish, current, Some((&draft.rules, &fault.to_string())))?;
        }
        // Claude tends to rename what it changes, but the name is the user's. A new strategy may not have one yet.
        if let Some(current) = current.filter(|c| !c.name.trim().is_empty()) {
            draft.rules.name.clone_from(&current.name);
        }
        draft.rules.validate()?;
        // One that still has a fault is given all the same: the editor shows where.
        Ok(draft)
    }

    /// What is wrong with a strategy's code, if anything. It is tried on made-up candles, as some mistakes only show there.
    pub fn check_strategy(&self, rules: &Rules) -> Option<Fault> {
        let code = rules.code.as_ref()?;
        let symbol = Symbol::new("SAMPLE").expect("a symbol");
        let series = self.sample.series(&symbol, Timeframe::M5, TRIED_ON, self.clock.now());
        self.scripts.check(code).and_then(|()| self.scripts.run(code, &series, Timeframe::M5, rules.session, true)).err()
    }

    /// Runs the code of a plan that has any.
    pub(crate) fn run_code(
        &self,
        plan: Plan,
        instrument: &Instrument,
        series: &Series,
        timeframe: Timeframe,
    ) -> Result<Option<Run>, AppError> {
        let Some((rules, code)) = plan.code().and_then(|rules| Some((rules, rules.code.as_ref()?))) else { return Ok(None) };
        let run = self.scripts.run(code, series, timeframe, rules.session, instrument.can_short());
        Ok(Some(run.map_err(DomainError::Code)?))
    }

    /// A strategy written out as code. None is the built-in rule.
    pub fn strategy_code(&self, rules: Option<&Rules>) -> Result<Rules, AppError> {
        Ok(match rules {
            Some(rules) => as_code(rules),
            None => {
                let code = Some(code::built_in(&self.settings()?.strategy));
                Rules { name: "Built-in trend rule".into(), code, ..Rules::default() }
            }
        })
    }

    pub fn export_mql5(&self, rules: &Rules) -> Result<PathBuf, AppError> {
        rules.validate()?;
        if rules.code.is_some() {
            return Err(DomainError::Unfit("a strategy written in code can't be exported to MQL5 yet").into());
        }
        Ok(self.exporter.mql5(rules)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Tested,
        fakes::{World, buy_and_stop, coded, desk},
    };
    use signaldesk_domain::strategy::Stance;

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

    #[test]
    fn code_decides_the_chart_the_signal_and_the_backtest() {
        let (desk, _) = desk(World::sample());
        let symbol = Symbol::new("AAPL").unwrap();
        let mut settings = desk.settings().unwrap();
        settings.strategies.push(coded("// Always long.\nLONG"));
        settings.instruments[0].strategy = Some("Coded".into());
        desk.save_settings(&settings).unwrap();
        let chart = desk.chart(&symbol, Timeframe::D1).unwrap();
        assert_eq!((chart.strategy.as_str(), chart.rule, chart.unfit), ("Coded", vec!["Always long".to_owned()], None));
        assert_eq!(chart.signal.unwrap().stance, Stance::Long);
        assert_eq!(desk.backtest(&symbol, Timeframe::D1, None, Tested::Followed).unwrap().report.trades.len(), 1);
        assert!(desk.watchlist().unwrap()[0].action.is_some());
        assert_eq!(
            desk.export_mql5(&settings.strategies[0]).unwrap_err().to_string(),
            "a strategy written in code can't be exported to MQL5 yet"
        );
    }

    #[test]
    fn code_that_fails_gives_no_signal_and_says_where() {
        let (desk, world) = desk(World::sample());
        let symbol = Symbol::new("AAPL").unwrap();
        let mut settings = desk.settings().unwrap();
        settings.strategies.push(coded("wrong"));
        settings.instruments[0].strategy = Some("Coded".into());
        assert!(desk.save_settings(&settings).unwrap_err().to_string().contains("Coded: line 2 of the code: that is wrong"));
        // One that got there all the same doesn't stand in the way of other changes.
        world.put_settings(settings.clone());
        settings.model = "another".into();
        desk.save_settings(&settings).unwrap();
        let chart = desk.chart(&symbol, Timeframe::D1).unwrap();
        assert_eq!((chart.unfit.as_deref(), chart.signal), (Some("line 2 of the code: that is wrong"), None));
        assert_eq!(desk.watchlist().unwrap()[0].action, None);
        assert!(desk.backtest(&symbol, Timeframe::D1, None, Tested::Followed).is_err());
        let run = desk.analyse(Timeframe::D1, false).unwrap();
        assert_eq!(run.problems.iter().filter(|(about, _)| about == "AAPL").count(), 1);
    }

    #[test]
    fn a_draft_with_a_fault_goes_back_once_and_the_pullback_goes_as_code() {
        let (desk, world) = desk(World::sample());
        desk.sign_in(&mut |_| {}).unwrap();
        world.will_draft(coded("wrong"));
        assert_eq!(desk.draft_strategy("do it", None).unwrap().rules, coded("wrong"));
        assert_eq!(world.questions(), ["do it", "line 2 of the code: that is wrong"]);
        let glow = signaldesk_domain::rules::presets().into_iter().find(|p| p.pullback.is_some()).unwrap();
        world.will_draft(coded("LONG"));
        assert_eq!(desk.draft_strategy("one trade a day", Some(&glow)).unwrap().rules.name, glow.name);
        assert!(world.changed().unwrap().code.unwrap().contains("old_weight"));
    }
}
