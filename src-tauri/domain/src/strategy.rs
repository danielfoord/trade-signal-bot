//! The rule: the direction of two moving averages, with an RSI filter on new positions.

use crate::{DomainError, indicators, market::Series};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Strategy {
    pub fast: usize,
    pub slow: usize,
    pub rsi_period: usize,
    /// No new long above this RSI.
    pub rsi_max_long: f64,
    /// No new short below this RSI.
    pub rsi_min_short: f64,
}

impl Default for Strategy {
    fn default() -> Self {
        Self { fast: 20, slow: 50, rsi_period: 14, rsi_max_long: 70.0, rsi_min_short: 30.0 }
    }
}

impl Strategy {
    pub fn validate(&self) -> Result<(), DomainError> {
        let fail = |why| Err(DomainError::InvalidStrategy(why));
        if self.fast == 0 || self.fast >= self.slow {
            return fail("the fast average must be shorter than the slow one, and at least 1");
        }
        if self.slow > 1000 {
            return fail("the slow average is at most 1000 candles");
        }
        if !(1..=1000).contains(&self.rsi_period) {
            return fail("the RSI period must be 1 to 1000");
        }
        if ![self.rsi_max_long, self.rsi_min_short].iter().all(|v| (0.0..=100.0).contains(v)) {
            return fail("RSI limits run from 0 to 100");
        }
        Ok(())
    }

    /// The candles needed before the rule can say anything.
    pub fn warm_up(&self) -> usize {
        self.slow.max(self.rsi_period + 1)
    }

    /// The position to hold, decided at each candle's close.
    pub fn stances(&self, series: &Series, can_short: bool) -> Vec<Stance> {
        let closes = series.closes();
        let fast = indicators::sma(&closes, self.fast);
        let slow = indicators::sma(&closes, self.slow);
        let rsi = indicators::rsi(&closes, self.rsi_period);
        let mut current = Stance::Flat;
        (0..closes.len())
            .map(|i| {
                if let (Some(f), Some(s), Some(r)) = (fast[i], slow[i], rsi[i]) {
                    let trend = if f > s {
                        Stance::Long
                    } else if f < s && can_short {
                        Stance::Short
                    } else {
                        Stance::Flat
                    };
                    let stretched = (trend == Stance::Long && r > self.rsi_max_long) || (trend == Stance::Short && r < self.rsi_min_short);
                    if trend != current {
                        current = if stretched { Stance::Flat } else { trend };
                    }
                }
                current
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stance {
    Long,
    Flat,
    Short,
}

impl Stance {
    pub fn sign(self) -> f64 {
        match self {
            Self::Long => 1.0,
            Self::Flat => 0.0,
            Self::Short => -1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::fixtures::{series, wave};

    const P: Strategy = Strategy { fast: 5, slow: 20, rsi_period: 14, rsi_max_long: 70.0, rsi_min_short: 30.0 };

    #[test]
    fn a_later_candle_never_changes_an_earlier_stance() {
        let all = wave(300);
        let full = P.stances(&all, true);
        for n in [50, 137, 299] {
            let part = Series::new(all.candles()[..n].to_vec());
            assert_eq!(P.stances(&part, true), full[..n]);
        }
    }

    #[test]
    fn only_those_that_may_short_do() {
        let s = wave(500);
        assert!(P.stances(&s, true).contains(&Stance::Short));
        assert!(!P.stances(&s, false).contains(&Stance::Short));
    }

    #[test]
    fn a_stretched_market_opens_nothing() {
        let rising = series(&(1..80).map(f64::from).collect::<Vec<_>>());
        assert!(P.stances(&rising, true).iter().all(|s| *s == Stance::Flat));
        let loose = Strategy { rsi_max_long: 100.0, ..P };
        assert_eq!(loose.stances(&rising, true).last(), Some(&Stance::Long));
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(Strategy::default().validate().is_ok());
        assert_eq!(Strategy::default().warm_up(), 50);
        for bad in [
            Strategy { fast: 0, ..P },
            Strategy { fast: 20, ..P },
            Strategy { slow: 1001, ..P },
            Strategy { rsi_period: 0, ..P },
            Strategy { rsi_max_long: 101.0, ..P },
            Strategy { rsi_min_short: f64::NAN, ..P },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }
}
