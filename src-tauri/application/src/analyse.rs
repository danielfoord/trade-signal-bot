//! Looks at the latest closed candle of everything on the watchlist, has Claude review new positions, keeps the
//! journal and tells the user.

use crate::{
    AppError, Blackout, Desk,
    ports::{Secret, Snapshot},
};
use chrono::NaiveDateTime;
use serde::Serialize;
use signaldesk_domain::{
    backtest,
    calendar::Calendar,
    indicators,
    market::{Instrument, Series, Timeframe},
    settings::Settings,
    signal::{Action, Proposal, Signal},
    strategy::{Plan, Stance},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    pub signal: Signal,
    /// It was in the journal already, so nothing was done.
    pub known: bool,
    /// A new position that waits for scheduled news to pass. It isn't journalled, so a later run decides it.
    pub waiting: Option<Blackout>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunReport {
    pub outcomes: Vec<Outcome>,
    pub problems: Vec<(String, AppError)>,
}

impl RunReport {
    /// When a position that is waiting for news to pass should be looked at again. `otherwise` is used when it
    /// can't be told when that is, or nothing waits.
    pub fn look_again(&self, otherwise: NaiveDateTime, soon: NaiveDateTime) -> NaiveDateTime {
        self.outcomes.iter().filter_map(|o| o.waiting.as_ref()).map(|w| w.until.unwrap_or(soon)).fold(otherwise, NaiveDateTime::min)
    }
}

/// How many candles Claude gets to see.
const SEEN_BY_CLAUDE: usize = 60;

pub(crate) fn snapshot(plan: Plan, instrument: &Instrument, series: &Series, timeframe: Timeframe) -> Option<Snapshot> {
    let candles = series.candles();
    let last = series.last()?;
    let i = candles.len() - 1;
    let stances = plan.stances(series, timeframe, instrument.can_short());
    let recent = backtest::run(series, plan, instrument, timeframe, candles.len() * 7 / 10);
    Some(Snapshot {
        symbol: instrument.symbol.to_string(),
        timeframe: timeframe.name(),
        as_of: last.time,
        rule_previous: stances[i.saturating_sub(1)],
        rule_target: stances[i],
        close: last.close,
        rule: plan.sentences(instrument.can_short()),
        indicators: plan.lines(series).into_iter().map(|l| (l.name, l.values[i])).collect(),
        rsi: plan.rsi(series)[i],
        atr_14: indicators::atr(candles, 14)[i],
        last_candles: candles[candles.len().saturating_sub(SEEN_BY_CLAUDE)..].to_vec(),
        backtest_recent: recent.stats,
        news: None,
        blackout: None,
    })
}

impl Desk {
    /// `review` false leaves Claude out, as for a try without a key.
    pub fn analyse(&self, timeframe: Timeframe, review: bool) -> Result<RunReport, AppError> {
        let settings = self.settings()?;
        let journal = self.journal.read()?;
        let mut report = RunReport::default();
        let (calendar, trouble) = self.current_calendar(&settings);
        if let Some(e) = trouble {
            report.problems.push(("calendar".into(), e));
        }
        for instrument in &settings.instruments {
            match self.analyse_one(&settings, instrument, timeframe, &journal, calendar.as_ref(), review) {
                Ok((outcome, warnings)) => {
                    report.outcomes.push(outcome);
                    report.problems.extend(warnings.into_iter().map(|e| (instrument.symbol.to_string(), e)));
                }
                Err(e) => report.problems.push((instrument.symbol.to_string(), e)),
            }
        }
        Ok(report)
    }

    fn analyse_one(
        &self,
        settings: &Settings,
        instrument: &Instrument,
        timeframe: Timeframe,
        journal: &[Signal],
        calendar: Option<&Calendar>,
        review: bool,
    ) -> Result<(Outcome, Vec<AppError>), AppError> {
        let series = self.series(settings, instrument, timeframe)?;
        let plan = settings.plan(instrument);
        let run = self.run_code(plan, instrument, &series, timeframe)?;
        let plan = plan.after(run.as_ref());
        let proposal = Proposal::from_rule(&series, plan, instrument, timeframe)?;
        let journalled = journal.iter().find(|s| s.symbol == instrument.symbol && s.timeframe == timeframe && s.time == proposal.time());
        let mut warnings = Vec::new();
        if let (Some(signal), false) = (journalled, settings.sample_data) {
            return Ok((Outcome { signal: signal.clone(), known: true, waiting: None }, warnings));
        }
        let blackout = self.blackout(settings, instrument, calendar);
        // With nothing to close there is nothing to say yet. Asking Claude can wait too.
        if let Some(waiting) = blackout.clone().filter(|_| proposal.needs_review() && proposal.stances().0 == Stance::Flat) {
            let signal = proposal.decide(None, Some(waiting.reason.clone()));
            return Ok((Outcome { signal, known: false, waiting: Some(waiting) }, warnings));
        }
        // A failed review journals nothing, so that the next run tries again.
        let said = match snapshot(plan, instrument, &series, timeframe) {
            Some(mut snapshot) if review && proposal.needs_review() && blackout.is_none() => {
                let key = self.credential()?;
                if settings.news_in_review && !settings.sample_data {
                    // The review goes ahead without the news if it can't be read.
                    match self.sentiment(&instrument.symbol, false) {
                        Ok(read) => snapshot.news = Some(read),
                        Err(e) => warnings.push(e),
                    }
                }
                Some(self.claude.review(&key, &settings.model, &snapshot)?)
            }
            _ => None,
        };
        let signal = proposal.decide(said, blackout.map(|b| b.reason));
        // Made-up candles never reach the journal: it is the only honest record.
        if !settings.sample_data {
            self.journal.append(&signal)?;
            if signal.action != Action::Hold
                && let Some(url) = self.secrets.get(Secret::WebhookUrl)?
            {
                warnings.extend(self.webhook.send(&url, &describe(&signal)).err().map(AppError::from));
            }
        }
        Ok((Outcome { signal, known: false, waiting: None }, warnings))
    }
}

fn stance_name(stance: Stance) -> &'static str {
    match stance {
        Stance::Long => "long",
        Stance::Flat => "flat",
        Stance::Short => "short",
    }
}

/// A signal in words, for a message or the terminal.
pub fn describe(s: &Signal) -> String {
    let action = match s.action {
        Action::Buy => "BUY",
        Action::Sell => "SELL",
        Action::Hold => "HOLD",
    };
    let mut text = format!(
        "{} [{}] {action} (target {}) at close {:.5}, candle {}",
        s.symbol,
        s.timeframe.name(),
        stance_name(s.stance),
        s.close,
        s.time
    );
    if s.vetoed {
        text += " [new position vetoed by Claude]";
    }
    if let Some(news) = &s.held_for {
        text += &format!(" [no new position: {news}]");
    }
    if let Some(r) = &s.review {
        text += &format!(
            "\n  Claude: {:?}, {:?} confidence. {}\n  Invalid if: {}\n  Risks: {}",
            r.verdict,
            r.confidence,
            r.rationale,
            r.invalidation,
            r.risks.join("; ")
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{World, desk};
    use signaldesk_domain::review::Verdict;

    #[test]
    fn a_new_position_is_reviewed_journalled_and_sent() {
        let (desk, world) = desk(World::buying());
        desk.sign_in(&mut |_| {}).unwrap();
        desk.set_secret(Secret::WebhookUrl, "https://hook").unwrap();
        let report = desk.analyse(Timeframe::D1, true).unwrap();
        assert!(report.problems.iter().all(|(s, _)| s != "AAPL"));
        let signal = &report.outcomes[0].signal;
        assert_eq!((signal.action, signal.vetoed), (Action::Buy, false));
        assert_eq!(world.journal().len(), 1);
        assert_eq!(world.reviews(), 1);
        assert!(world.sent()[0].contains("BUY"));
        // The same candle again: nothing is asked, written or sent.
        let again = desk.analyse(Timeframe::D1, true).unwrap();
        assert!(again.outcomes[0].known);
        assert_eq!((world.journal().len(), world.reviews(), world.sent().len()), (1, 1, 1));
    }

    #[test]
    fn a_waiting_position_brings_the_next_look_forward() {
        use signaldesk_domain::calendar::Impact;
        let (desk, world) = desk(World::buying());
        world.add_event(Impact::High, 0);
        let report = desk.analyse(Timeframe::D1, false).unwrap();
        let until = report.outcomes[0].waiting.as_ref().unwrap().until.unwrap();
        let later = until + chrono::TimeDelta::days(1);
        assert_eq!(report.look_again(later, later), until);
        assert_eq!(RunReport::default().look_again(later, until), later);
    }

    #[test]
    fn a_veto_keeps_quiet() {
        let (desk, world) = desk(World::buying());
        world.set_verdict(Verdict::Disagree);
        desk.sign_in(&mut |_| {}).unwrap();
        desk.set_secret(Secret::WebhookUrl, "https://hook").unwrap();
        let signal = desk.analyse(Timeframe::D1, true).unwrap().outcomes[0].signal.clone();
        assert_eq!((signal.action, signal.vetoed), (Action::Hold, true));
        assert!(world.sent().is_empty());
        assert!(describe(&signal).contains("vetoed"));
    }

    #[test]
    fn a_missing_key_journals_nothing() {
        let (desk, world) = desk(World::buying());
        let report = desk.analyse(Timeframe::D1, true).unwrap();
        assert_eq!(report.problems[0].1, AppError::SignedOut);
        assert!(world.journal().is_empty());
        // Without Claude it goes through.
        assert_eq!(desk.analyse(Timeframe::D1, false).unwrap().outcomes[0].signal.review, None);
        assert_eq!(world.journal().len(), 1);
    }

    #[test]
    fn a_webhook_that_fails_is_a_warning_and_the_signal_stands() {
        let (desk, world) = desk(World::buying());
        world.fail_webhook();
        desk.set_secret(Secret::WebhookUrl, "https://hook").unwrap();
        let report = desk.analyse(Timeframe::D1, false).unwrap();
        assert_eq!((report.outcomes.len(), world.journal().len()), (1, 1));
        assert!(report.problems.iter().any(|(s, e)| s == "AAPL" && e.to_string().contains("500")));
    }

    #[test]
    fn made_up_candles_are_never_journalled() {
        let (desk, world) = desk(World::sample());
        let report = desk.analyse(Timeframe::D1, false).unwrap();
        assert_eq!(report.outcomes.len(), 4);
        assert!(world.journal().is_empty());
    }

    #[test]
    fn no_candles_is_a_problem_of_that_instrument() {
        let (desk, _) = desk(World::default());
        let report = desk.analyse(Timeframe::D1, false).unwrap();
        assert_eq!(report.problems.len(), 4);
        assert!(report.problems[0].1.to_string().contains("no candles for AAPL at 1day"));
    }
}
