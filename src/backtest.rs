//! A stance decided at one close is filled at the next open.
use crate::{
    config::{Instrument, Interval},
    data::Candle,
    strategy::Stance,
};
use serde::Serialize;

#[derive(Debug, Default, Serialize)]
pub struct Stats {
    pub bars: usize,
    pub total_return_pct: f64,
    pub buy_hold_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe: f64,
    pub trades: usize,
    pub win_rate_pct: f64,
}

/// Evaluates bars `from..`, starting flat. An open trade is marked at the last close.
pub fn run(
    candles: &[Candle],
    stances: &[Stance],
    inst: &Instrument,
    interval: Interval,
    from: usize,
) -> Stats {
    let per_day = interval.bars_per_day(inst.market);
    let from = from.max(1);
    if candles.len() <= from {
        return Stats::default();
    }
    let cost = inst.cost_bps / 10_000.0;
    let financing = inst.financing_bps / 10_000.0 / per_day;
    let (mut equity, mut peak, mut max_dd) = (1.0_f64, 1.0_f64, 0.0_f64);
    let (mut held, mut entry_equity) = (Stance::Flat, 1.0_f64);
    let (mut trades, mut wins) = (0usize, 0usize);
    let mut returns = Vec::with_capacity(candles.len() - from);

    for i in from..candles.len() {
        let (prev, bar) = (&candles[i - 1], &candles[i]);
        let before = equity;
        // Overnight gap belongs to the old position.
        equity *= 1.0 + held.sign() * (bar.open / prev.close - 1.0);
        let target = stances[i - 1];
        if target != held {
            if held != Stance::Flat {
                equity *= 1.0 - cost;
                trades += 1;
                wins += usize::from(equity > entry_equity);
            }
            if target != Stance::Flat {
                entry_equity = equity;
                equity *= 1.0 - cost;
            }
            held = target;
        }
        equity *= 1.0 + held.sign() * (bar.close / bar.open - 1.0);
        if held != Stance::Flat {
            equity *= 1.0 - financing;
        }
        returns.push(equity / before - 1.0);
        peak = peak.max(equity);
        max_dd = max_dd.max(1.0 - equity / peak);
    }
    if held != Stance::Flat {
        trades += 1;
        wins += usize::from(equity > entry_equity);
    }

    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let sd = (returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / n).sqrt();
    Stats {
        bars: returns.len(),
        total_return_pct: (equity - 1.0) * 100.0,
        buy_hold_pct: (candles[candles.len() - 1].close / candles[from - 1].close - 1.0) * 100.0,
        max_drawdown_pct: max_dd * 100.0,
        sharpe: if sd > 0.0 {
            mean / sd * (252.0 * per_day).sqrt()
        } else {
            0.0
        },
        trades,
        win_rate_pct: if trades > 0 {
            wins as f64 / trades as f64 * 100.0
        } else {
            0.0
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Market;

    fn bar(open: f64, close: f64) -> Candle {
        Candle {
            time: "2026-01-01T00:00:00".parse().unwrap(),
            open,
            high: open.max(close),
            low: open.min(close),
            close,
        }
    }

    fn inst(cost_bps: f64) -> Instrument {
        Instrument {
            symbol: "T".into(),
            market: Market::Forex,
            cost_bps,
            financing_bps: 0.0,
        }
    }

    #[test]
    fn fills_at_next_open() {
        // The jump from 100 to 200 happens before the fill, so it is not earned.
        let c = [bar(100.0, 100.0), bar(200.0, 220.0)];
        let s = run(
            &c,
            &[Stance::Long, Stance::Long],
            &inst(0.0),
            Interval::Day,
            1,
        );
        assert!((s.total_return_pct - 10.0).abs() < 1e-9);
        assert_eq!((s.trades, s.win_rate_pct), (1, 100.0));
    }

    #[test]
    fn costs_reduce_return_and_short_gains_on_falls() {
        let c = [bar(100.0, 100.0), bar(100.0, 90.0)];
        let free = run(&c, &[Stance::Short; 2], &inst(0.0), Interval::Day, 1);
        let paid = run(&c, &[Stance::Short; 2], &inst(10.0), Interval::Day, 1);
        assert!((free.total_return_pct - 10.0).abs() < 1e-9);
        assert!(paid.total_return_pct < free.total_return_pct);
    }
}
