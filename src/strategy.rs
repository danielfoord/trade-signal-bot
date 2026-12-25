//! Trend rule: moving-average direction, with an RSI filter on new entries.
use crate::{config::Strategy, data::Candle, indicators};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stance {
    Long,
    Flat,
    Short,
}

impl Stance {
    pub fn sign(self) -> f64 {
        match self {
            Stance::Long => 1.0,
            Stance::Flat => 0.0,
            Stance::Short => -1.0,
        }
    }
}

/// Target position decided at each bar's close.
pub fn stances(candles: &[Candle], p: Strategy, can_short: bool) -> Vec<Stance> {
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let fast = indicators::sma(&closes, p.fast);
    let slow = indicators::sma(&closes, p.slow);
    let rsi = indicators::rsi(&closes, p.rsi_period);
    let mut current = Stance::Flat;
    (0..candles.len())
        .map(|i| {
            if let (Some(f), Some(s), Some(r)) = (fast[i], slow[i], rsi[i]) {
                let trend = if f > s {
                    Stance::Long
                } else if f < s && can_short {
                    Stance::Short
                } else {
                    Stance::Flat
                };
                let stretched = (trend == Stance::Long && r > p.rsi_max_long)
                    || (trend == Stance::Short && r < p.rsi_min_short);
                if trend != current {
                    current = if stretched { Stance::Flat } else { trend };
                }
            }
            current
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Interval, data::synthetic};

    const P: Strategy = Strategy {
        fast: 5,
        slow: 20,
        rsi_period: 14,
        rsi_max_long: 70.0,
        rsi_min_short: 30.0,
    };

    #[test]
    fn no_lookahead() {
        let c = synthetic("X", Interval::Day, 300);
        let full = stances(&c, P, true);
        for n in [50, 137, 299] {
            assert_eq!(stances(&c[..n], P, true), full[..n]);
        }
    }

    #[test]
    fn stocks_never_short() {
        assert!(!stances(&synthetic("Y", Interval::Day, 500), P, false).contains(&Stance::Short));
    }
}
