//! Whether Claude's say adds anything: how signals did that it agreed with, against those it didn't.
//! Only signals journalled at the time count. Judging old candles would let Claude use what it already knows.

use crate::{
    market::{Series, Symbol, Timeframe},
    review::Verdict,
    signal::Signal,
    strategy::Stance,
};
use serde::Serialize;
use std::collections::HashMap;

/// Below this many on each side, the difference says nothing.
pub const ENOUGH: usize = 30;

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Group {
    pub count: usize,
    pub mean_pct: f64,
}

impl Group {
    fn add(&mut self, pct: f64) {
        self.count += 1;
        self.mean_pct += (pct - self.mean_pct) / self.count as f64;
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Scorecard {
    pub horizon: usize,
    pub agreed: Group,
    pub disagreed: Group,
}

impl Scorecard {
    pub fn conclusive(&self) -> bool {
        self.agreed.count >= ENOUGH && self.disagreed.count >= ENOUGH
    }
}

/// The return in the signal's direction from the next open to `horizon` candles later, before costs.
/// None while that candle hasn't closed yet.
pub fn outcome(signal: &Signal, series: &Series, horizon: usize) -> Option<f64> {
    if signal.stance == Stance::Flat || horizon == 0 {
        return None;
    }
    let i = series.index_of(signal.time)?;
    let entry = series.candles().get(i + 1)?;
    let exit = series.candles().get(i + horizon)?;
    Some(signal.stance.sign() * (exit.close / entry.open - 1.0) * 100.0)
}

pub fn score(journal: &[Signal], data: &HashMap<(Symbol, Timeframe), Series>, horizon: usize) -> Scorecard {
    let mut card = Scorecard { horizon, ..Scorecard::default() };
    for signal in journal {
        let (Some(review), Some(series)) = (&signal.review, data.get(&(signal.symbol.clone(), signal.timeframe))) else {
            continue;
        };
        if let Some(pct) = outcome(signal, series, horizon) {
            match review.verdict {
                Verdict::Agree => card.agreed.add(pct),
                Verdict::Disagree => card.disagreed.add(pct),
            }
        }
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        market::fixtures::{day, series},
        review::{Confidence, Review},
        signal::Action,
    };

    fn signal(at: i64, stance: Stance, verdict: Option<Verdict>) -> Signal {
        Signal {
            symbol: Symbol::new("A").unwrap(),
            timeframe: Timeframe::D1,
            time: day(at),
            close: 1.0,
            previous: Stance::Flat,
            stance,
            action: Action::Buy,
            vetoed: false,
            held_for: None,
            review: verdict.map(|v| Review {
                verdict: v,
                confidence: Confidence::Low,
                rationale: String::new(),
                invalidation: String::new(),
                risks: vec![],
            }),
        }
    }

    #[test]
    fn each_side_is_averaged_on_its_own() {
        let data = HashMap::from([((Symbol::new("A").unwrap(), Timeframe::D1), series(&[10.0, 10.0, 11.0, 12.0]))]);
        let journal = [
            signal(0, Stance::Long, Some(Verdict::Agree)),
            signal(1, Stance::Long, Some(Verdict::Agree)),
            signal(0, Stance::Short, Some(Verdict::Disagree)),
            signal(0, Stance::Long, None),
            signal(3, Stance::Long, Some(Verdict::Agree)),
            signal(9, Stance::Long, Some(Verdict::Agree)),
            signal(0, Stance::Flat, Some(Verdict::Agree)),
        ];
        let card = score(&journal, &data, 2);
        assert_eq!((card.agreed.count, card.disagreed.count), (2, 1));
        assert!((card.agreed.mean_pct - 15.0).abs() < 1e-9);
        assert!((card.disagreed.mean_pct + 10.0).abs() < 1e-9);
        assert!(!card.conclusive());
        assert_eq!(outcome(&journal[0], &series(&[1.0]), 0), None);
    }
}
