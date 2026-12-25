//! Turns stances into alerts, keeps a forward-test journal and scores it.
use crate::{
    claude::{Review, Verdict},
    config::Interval,
    data::Candle,
    strategy::Stance,
};
use anyhow::Result;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io::Write, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Action {
    Buy,
    Sell,
    Hold,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Signal {
    pub symbol: String,
    pub interval: Interval,
    pub time: NaiveDateTime,
    pub close: f64,
    pub stance: Stance,
    pub action: Action,
    pub vetoed: bool,
    pub review: Option<Review>,
}

/// Claude may veto a new position, but can never create one or block an exit.
pub fn decide(previous: Stance, stance: Stance, review: Option<&Review>) -> (Action, bool) {
    if previous == stance {
        return (Action::Hold, false);
    }
    let action = if stance.sign() > previous.sign() {
        Action::Buy
    } else {
        Action::Sell
    };
    let vetoed = review.is_some_and(|r| r.verdict == Verdict::Disagree);
    if !vetoed || stance == Stance::Flat {
        (action, false)
    } else if previous == Stance::Flat {
        (Action::Hold, true)
    } else {
        // Reversal: still close the old position, but do not open the new one.
        (action, true)
    }
}

pub fn read_journal(path: &Path) -> Result<Vec<Signal>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    fs::read_to_string(path)?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| Ok(serde_json::from_str(l)?))
        .collect()
}

pub fn append(path: &Path, signal: &Signal) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{}", serde_json::to_string(signal)?)?;
    Ok(())
}

#[derive(Debug, Default, PartialEq)]
pub struct Group {
    pub count: usize,
    pub mean_pct: f64,
}

/// Return in the signal's direction, from the next open to `horizon` bars later,
/// split by Claude's verdict. Costs are not included.
pub fn score(
    interval: Interval,
    journal: &[Signal],
    data: &HashMap<String, Vec<Candle>>,
    horizon: usize,
) -> (Group, Group) {
    let mut groups = [Group::default(), Group::default()];
    for s in journal
        .iter()
        .filter(|s| s.stance != Stance::Flat && s.interval == interval)
    {
        let (Some(review), Some(candles)) = (&s.review, data.get(&s.symbol)) else {
            continue;
        };
        let Some(i) = candles.iter().position(|c| c.time == s.time) else {
            continue;
        };
        let (Some(entry), Some(exit)) = (candles.get(i + 1), candles.get(i + horizon)) else {
            continue;
        };
        let g = &mut groups[usize::from(review.verdict == Verdict::Disagree)];
        g.count += 1;
        let pct = s.stance.sign() * (exit.close / entry.open - 1.0) * 100.0;
        g.mean_pct += (pct - g.mean_pct) / g.count as f64;
    }
    let [agree, disagree] = groups;
    (agree, disagree)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(verdict: Verdict) -> Review {
        Review {
            verdict,
            confidence: "low".into(),
            rationale: String::new(),
            invalidation: String::new(),
            risks: vec![],
        }
    }

    #[test]
    fn veto_rules() {
        use Stance::*;
        let no = review(Verdict::Disagree);
        let yes = review(Verdict::Agree);
        assert_eq!(decide(Flat, Long, Some(&yes)), (Action::Buy, false));
        assert_eq!(decide(Flat, Long, Some(&no)), (Action::Hold, true));
        assert_eq!(decide(Long, Flat, Some(&no)), (Action::Sell, false));
        assert_eq!(decide(Long, Short, Some(&no)), (Action::Sell, true));
        assert_eq!(decide(Flat, Flat, Some(&yes)), (Action::Hold, false));
    }
}
