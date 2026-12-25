//! Reading only: the watchlist, a chart, a backtest and the scorecard.

use crate::{AppError, BacktestView, ChartView, Desk, JournalRow, Mark, ScorecardView, WatchRow};
use signaldesk_domain::{
    DomainError, backtest,
    code::Run,
    indicators,
    market::{Series, Symbol, Timeframe},
    rules::Rules,
    scorecard,
    signal::{Action, Proposal},
    strategy::{Line, Plan, Stance},
};
use std::collections::{HashMap, hash_map::Entry};

/// Candles on a chart.
const ON_CHART: usize = 500;
const AFTER: usize = 10;

/// Which strategy to backtest on an instrument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tested<'a> {
    /// The one the instrument follows.
    Followed,
    BuiltIn,
    Own(&'a Rules),
}

impl Desk {
    pub fn watchlist(&self) -> Result<Vec<WatchRow>, AppError> {
        let settings = self.settings()?;
        let journal = self.journal.read()?;
        let mut rows = Vec::new();
        let (calendar, _) = self.current_calendar(&settings);
        for instrument in &settings.instruments {
            let mut row = WatchRow {
                symbol: instrument.symbol.to_string(),
                class: instrument.class,
                price: None,
                change_pct: None,
                recent: Vec::new(),
                action: None,
                vetoed: false,
            };
            // One without candles yet still has its row.
            if let Ok(series) = self.series(&settings, instrument, settings.timeframe) {
                let closes = series.closes();
                row.price = closes.last().copied();
                row.change_pct = closes.len().checked_sub(2).map(|i| (closes[i + 1] / closes[i] - 1.0) * 100.0);
                row.recent = closes[closes.len().saturating_sub(30)..].to_vec();
                let known = journal.iter().find(|s| {
                    !settings.sample_data
                        && s.symbol == instrument.symbol
                        && s.timeframe == settings.timeframe
                        && Some(s.time) == series.last().map(|c| c.time)
                });
                let signal = match known {
                    Some(signal) => Some(signal.clone()),
                    None => {
                        let news = self.blackout(&settings, instrument, calendar.as_ref()).map(|b| b.reason);
                        let plan = settings.plan(instrument);
                        // Code that fails says so on the chart.
                        let run = self.run_code(plan, instrument, &series, settings.timeframe);
                        run.and_then(|run| Ok(Proposal::from_rule(&series, plan.after(run.as_ref()), instrument, settings.timeframe)?))
                            .ok()
                            .map(|p| p.decide(None, news))
                    }
                };
                row.action = signal.as_ref().map(|s| s.action);
                row.vetoed = signal.is_some_and(|s| s.vetoed);
            }
            rows.push(row);
        }
        Ok(rows)
    }

    pub fn chart(&self, symbol: &Symbol, timeframe: Timeframe) -> Result<ChartView, AppError> {
        let settings = self.settings()?;
        let instrument = settings.instrument(symbol)?;
        let series = self.series(&settings, instrument, timeframe)?;
        let plan = settings.plan(instrument);
        let (run, fault) = match self.run_code(plan, instrument, &series, timeframe) {
            Ok(run) => (run, None),
            Err(e) => (Some(Run::idle(series.len())), Some(e.to_string())),
        };
        let plan = plan.after(run.as_ref());
        let candles = series.candles();
        let rsi = plan.rsi(&series);
        let atr = indicators::atr(candles, 14).last().copied().flatten();
        let stances = plan.stances(&series, timeframe, instrument.can_short());
        let from = candles.len().saturating_sub(ON_CHART);
        let marks = (from.max(1)..candles.len())
            .filter(|&i| stances[i] != stances[i - 1])
            .map(|i| {
                let rising = stances[i].sign() > stances[i - 1].sign();
                let direction = if stances[i] == Stance::Flat { if rising { 1.0 } else { -1.0 } } else { stances[i].sign() };
                let after_pct = candles.get(i + AFTER).map(|later| direction * (later.close / candles[i + 1].open - 1.0) * 100.0);
                Mark {
                    time: candles[i].time,
                    action: if rising { Action::Buy } else { Action::Sell },
                    close: candles[i].close,
                    rsi: rsi[i],
                    after_pct,
                }
            })
            .collect();
        let journal = self.journal.read()?;
        let known = journal.iter().find(|s| {
            !settings.sample_data && s.symbol == *symbol && s.timeframe == timeframe && Some(s.time) == series.last().map(|c| c.time)
        });
        let signal = known.cloned().or_else(|| {
            if fault.is_some() {
                return None;
            }
            let calendar = self.current_calendar(&settings).0;
            let news = self.blackout(&settings, instrument, calendar.as_ref()).map(|b| b.reason);
            Proposal::from_rule(&series, plan, instrument, timeframe).ok().map(|p| p.decide(None, news))
        });
        let report = backtest::run(&series, plan, instrument, timeframe, plan.warm_up());
        Ok(ChartView {
            symbol: symbol.to_string(),
            timeframe: timeframe.name(),
            candles: candles[from..].to_vec(),
            strategy: plan.name().to_owned(),
            rule: plan.sentences(instrument.can_short()),
            unfit: plan.fits(timeframe, instrument.class).err().map(|e| e.to_string()).or(fault),
            caveat: plan.caveat(&series),
            lines: plan.lines(&series).into_iter().map(|l| Line { values: l.values[from..].to_vec(), ..l }).collect(),
            rsi_period: plan.rsi_period(),
            rsi: rsi[from..].to_vec(),
            atr,
            marks,
            signal,
            backtest: report.stats,
            sample: settings.sample_data,
        })
    }

    /// `last` limits it to that many of the latest candles. Candles it lacks are downloaded.
    pub fn backtest(&self, symbol: &Symbol, timeframe: Timeframe, last: Option<usize>, tested: Tested) -> Result<BacktestView, AppError> {
        let settings = self.settings()?;
        let instrument = settings.instrument(symbol)?;
        let plan = match tested {
            Tested::Followed => settings.plan(instrument),
            Tested::BuiltIn => Plan::from(&settings.strategy),
            Tested::Own(rules) => {
                rules.validate()?;
                Plan::from(rules)
            }
        };
        plan.fits(timeframe, instrument.class)?;
        let series = self.series_or_download(&settings, instrument, timeframe)?;
        let run = self.run_code(plan, instrument, &series, timeframe)?;
        let plan = plan.after(run.as_ref());
        let warm_up = plan.warm_up();
        if series.len() <= warm_up {
            return Err(DomainError::NotEnoughCandles { needed: warm_up + 1, have: series.len() }.into());
        }
        let from = last.map_or(warm_up, |n| series.len().saturating_sub(n).max(warm_up));
        let report = backtest::run(&series, plan, instrument, timeframe, from);
        Ok(BacktestView {
            strategy: plan.name().to_owned(),
            rule: plan.sentences(instrument.can_short()),
            caveat: plan.caveat(&series),
            report,
        })
    }

    pub fn scorecard(&self, horizon: usize) -> Result<ScorecardView, AppError> {
        let settings = self.settings()?;
        let journal = self.journal.read()?;
        let mut data: HashMap<(Symbol, Timeframe), Series> = HashMap::new();
        for signal in &journal {
            let at = (signal.symbol.clone(), signal.timeframe);
            if let Entry::Vacant(empty) = data.entry(at) {
                empty.insert(self.candles.load(&signal.symbol, signal.timeframe)?);
            }
        }
        let horizon = horizon.clamp(1, 500);
        let card = scorecard::score(&journal, &data, horizon);
        let mut rows: Vec<JournalRow> = journal
            .into_iter()
            .filter(|s| s.review.is_some() && settings.instruments.iter().any(|i| i.symbol == s.symbol))
            .map(|signal| {
                let series = data.get(&(signal.symbol.clone(), signal.timeframe));
                let after_pct = series.and_then(|series| scorecard::outcome(&signal, series, horizon));
                JournalRow { signal, after_pct }
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.signal.time));
        Ok(ScorecardView { conclusive: card.conclusive(), card, rows })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{World, desk};

    fn symbol() -> Symbol {
        Symbol::new("AAPL").unwrap()
    }

    #[test]
    fn every_instrument_has_a_row_with_or_without_candles() {
        let (desk, _) = desk(World::buying());
        let rows = desk.watchlist().unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].action, Some(Action::Buy));
        assert_eq!(rows[0].recent.len(), 30);
        assert!(rows[0].price.is_some() && rows[0].change_pct.is_some());
        assert_eq!(rows[1].price, None);
    }

    #[test]
    fn a_chart_has_its_lines_marks_and_signal() {
        let (desk, world) = desk(World::sample());
        let view = desk.chart(&symbol(), Timeframe::D1).unwrap();
        assert_eq!((view.candles.len(), view.lines[0].values.len(), view.lines.len(), view.rsi.len()), (500, 500, 2, 500));
        assert_eq!(view.strategy, "Built-in trend rule");
        assert!(view.sample && !view.marks.is_empty() && view.signal.is_some() && view.atr.is_some());
        assert!(view.marks.iter().any(|m| m.after_pct.is_some()));
        assert!(view.marks.iter().all(|m| m.time >= view.candles[0].time));
        assert!(world.journal().is_empty());
    }

    #[test]
    fn a_backtest_can_be_limited_to_the_latest_candles() {
        let (desk, _) = desk(World::sample());
        let all = desk.backtest(&symbol(), Timeframe::D1, None, Tested::Followed).unwrap();
        let some = desk.backtest(&symbol(), Timeframe::D1, Some(100), Tested::Followed).unwrap();
        assert!(all.report.stats.bars > some.report.stats.bars);
        assert_eq!(some.report.stats.bars, 100);
    }

    #[test]
    fn the_scorecard_lists_what_claude_reviewed() {
        let (desk, _) = desk(World::buying());
        desk.sign_in(&mut |_| {}).unwrap();
        desk.analyse(Timeframe::D1, true).unwrap();
        let view = desk.scorecard(0).unwrap();
        assert_eq!((view.rows.len(), view.card.horizon, view.conclusive), (1, 1, false));
        // The candle after the signal hasn't come yet.
        assert_eq!(view.rows[0].after_pct, None);
    }
}
