//! What the rule would have done. A stance decided at one close is filled at the next open.

use crate::{
    market::{Instrument, Series, Timeframe},
    strategy::{Plan, Stance},
};
use chrono::NaiveDateTime;
use serde::Serialize;

/// One position, from fill to exit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trade {
    pub side: Stance,
    pub entry_time: NaiveDateTime,
    pub entry_price: f64,
    pub exit_time: NaiveDateTime,
    pub exit_price: f64,
    pub bars: usize,
    /// After costs and financing.
    pub return_pct: f64,
    /// Still open: valued at the last close.
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Point {
    pub time: NaiveDateTime,
    pub strategy_pct: f64,
    pub buy_hold_pct: f64,
    pub drawdown_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Stats {
    pub bars: usize,
    pub total_return_pct: f64,
    /// The return as a yearly rate. Zero over less than a month, where a yearly rate would mislead.
    pub cagr_pct: f64,
    pub buy_hold_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe: f64,
    pub sortino: f64,
    pub trades: usize,
    pub win_rate_pct: f64,
    /// Gains divided by losses. None without a losing trade.
    pub profit_factor: Option<f64>,
    pub time_in_market_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Report {
    pub stats: Stats,
    pub trades: Vec<Trade>,
    pub curve: Vec<Point>,
}

struct Position {
    side: Stance,
    entry_time: NaiveDateTime,
    entry_price: f64,
    entry_index: usize,
    entry_equity: f64,
}

/// Runs the rule over the candles from `from` on, starting with no position.
pub fn run(series: &Series, plan: Plan, instrument: &Instrument, timeframe: Timeframe, from: usize) -> Report {
    let stances = plan.stances(series, timeframe, instrument.can_short());
    simulate(series, &stances, instrument, timeframe, from)
}

pub(crate) fn simulate(series: &Series, stances: &[Stance], instrument: &Instrument, timeframe: Timeframe, from: usize) -> Report {
    let candles = series.candles();
    let from = from.max(1);
    if candles.len() <= from || stances.len() != candles.len() {
        return Report::default();
    }
    let per_day = timeframe.bars_per_day(instrument.class);
    let cost = instrument.costs.cost_bps / 10_000.0;
    let financing = instrument.costs.financing_bps / 10_000.0 / per_day;
    let base = candles[from - 1].close;

    let (mut equity, mut peak, mut max_drawdown) = (1.0_f64, 1.0_f64, 0.0_f64);
    let mut position: Option<Position> = None;
    let mut trades = Vec::new();
    let mut returns = Vec::with_capacity(candles.len() - from);
    let mut curve = Vec::with_capacity(candles.len() - from);
    let mut held_bars = 0usize;
    let trade = |p: Position, time, price, index: usize, equity: f64, open| Trade {
        side: p.side,
        entry_time: p.entry_time,
        entry_price: p.entry_price,
        exit_time: time,
        exit_price: price,
        bars: index - p.entry_index,
        return_pct: (equity / p.entry_equity - 1.0) * 100.0,
        open,
    };

    for i in from..candles.len() {
        let (previous, bar) = (&candles[i - 1], &candles[i]);
        let before = equity;
        let held = position.as_ref().map_or(Stance::Flat, |p| p.side);
        // The gap overnight belongs to the position held into it.
        equity *= 1.0 + held.sign() * (bar.open / previous.close - 1.0);
        let target = stances[i - 1];
        if target != held {
            if let Some(p) = position.take() {
                equity *= 1.0 - cost;
                trades.push(trade(p, bar.time, bar.open, i, equity, false));
            }
            if target != Stance::Flat {
                position =
                    Some(Position { side: target, entry_time: bar.time, entry_price: bar.open, entry_index: i, entry_equity: equity });
                equity *= 1.0 - cost;
            }
        }
        let held = position.as_ref().map_or(Stance::Flat, |p| p.side);
        equity *= 1.0 + held.sign() * (bar.close / bar.open - 1.0);
        if held != Stance::Flat {
            equity *= 1.0 - financing;
            held_bars += 1;
        }
        returns.push(equity / before - 1.0);
        peak = peak.max(equity);
        let drawdown = 1.0 - equity / peak;
        max_drawdown = max_drawdown.max(drawdown);
        curve.push(Point {
            time: bar.time,
            strategy_pct: (equity - 1.0) * 100.0,
            buy_hold_pct: (bar.close / base - 1.0) * 100.0,
            drawdown_pct: drawdown * 100.0,
        });
    }
    let end = candles.len() - 1;
    if let Some(p) = position.take() {
        trades.push(trade(p, candles[end].time, candles[end].close, end + 1, equity, true));
    }

    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let deviation = (returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / n).sqrt();
    let downside = (returns.iter().map(|r| r.min(0.0).powi(2)).sum::<f64>() / n).sqrt();
    let annual = |risk: f64| if risk > 0.0 { mean / risk * (252.0 * per_day).sqrt() } else { 0.0 };
    let wins = trades.iter().filter(|t| t.return_pct > 0.0).count();
    let gains: f64 = trades.iter().map(|t| t.return_pct.max(0.0)).sum();
    let losses: f64 = trades.iter().map(|t| (-t.return_pct).max(0.0)).sum();
    let stats = Stats {
        bars: returns.len(),
        total_return_pct: (equity - 1.0) * 100.0,
        cagr_pct: yearly_pct(equity, n / (252.0 * per_day)),
        buy_hold_pct: (candles[end].close / base - 1.0) * 100.0,
        max_drawdown_pct: max_drawdown * 100.0,
        sharpe: annual(deviation),
        sortino: annual(downside),
        trades: trades.len(),
        win_rate_pct: if trades.is_empty() { 0.0 } else { wins as f64 / trades.len() as f64 * 100.0 },
        profit_factor: (losses > 0.0).then_some(gains / losses),
        time_in_market_pct: held_bars as f64 / n * 100.0,
    };
    Report { stats, trades, curve }
}

pub(crate) fn yearly_pct(equity: f64, years: f64) -> f64 {
    if years >= 1.0 / 12.0 && equity > 0.0 { (equity.powf(1.0 / years) - 1.0) * 100.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        market::{AssetClass, Candle, Costs, Symbol, fixtures::day},
        strategy::Strategy,
    };

    #[test]
    fn a_yearly_rate_compounds_and_is_not_guessed_from_a_few_days() {
        assert!((yearly_pct(1.21, 2.0) - 10.0).abs() < 1e-9);
        assert_eq!(yearly_pct(1.21, 0.01), 0.0);
    }

    fn bars(open_close: &[(f64, f64)]) -> Series {
        Series::new(
            open_close.iter().enumerate().map(|(i, &(o, c))| Candle::new(day(i as i64), o, o.max(c), o.min(c), c).unwrap()).collect(),
        )
    }

    fn instrument(cost_bps: f64, financing_bps: f64) -> Instrument {
        Instrument {
            symbol: Symbol::new("T").unwrap(),
            class: AssetClass::Forex,
            strategy: None,
            short: None,
            costs: Costs { cost_bps, financing_bps },
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_fill_is_at_the_next_open() {
        // The jump from 100 to 200 comes before the fill, so it isn't earned.
        let s = bars(&[(100.0, 100.0), (200.0, 220.0)]);
        let r = simulate(&s, &[Stance::Long; 2], &instrument(0.0, 0.0), Timeframe::D1, 1);
        assert!(close(r.stats.total_return_pct, 10.0));
        assert_eq!((r.stats.trades, r.stats.win_rate_pct, r.stats.profit_factor), (1, 100.0, None));
        assert!(r.trades[0].open);
        assert_eq!((r.trades[0].entry_price, r.trades[0].exit_price, r.trades[0].bars), (200.0, 220.0, 1));
        assert!(close(r.stats.time_in_market_pct, 100.0));
    }

    #[test]
    fn a_closed_trade_and_its_costs() {
        let s = bars(&[(100.0, 100.0), (100.0, 100.0), (90.0, 90.0)]);
        let stances = [Stance::Short, Stance::Flat, Stance::Flat];
        let free = simulate(&s, &stances, &instrument(0.0, 0.0), Timeframe::D1, 1);
        let paid = simulate(&s, &stances, &instrument(10.0, 5.0), Timeframe::D1, 1);
        assert!(close(free.stats.total_return_pct, 10.0));
        assert!(paid.stats.total_return_pct < free.stats.total_return_pct);
        assert!(!free.trades[0].open);
        assert!(close(free.stats.buy_hold_pct, -10.0));
    }

    #[test]
    fn drawdown_and_losses() {
        let s = bars(&[(100.0, 100.0), (100.0, 110.0), (110.0, 88.0)]);
        let r = simulate(&s, &[Stance::Long; 3], &instrument(0.0, 0.0), Timeframe::D1, 1);
        assert!(close(r.stats.max_drawdown_pct, 20.0));
        assert!(close(r.curve[1].drawdown_pct, 20.0));
        assert_eq!(r.stats.profit_factor, Some(0.0));
        assert!(r.stats.sortino < 0.0);
    }

    #[test]
    fn a_stock_goes_short_once_the_user_allows_it() {
        let falling = bars(&(0..60).map(|i| (200.0 - f64::from(i), 200.0 - f64::from(i))).collect::<Vec<_>>());
        let strategy = Strategy { fast: 2, slow: 5, rsi_min_short: 0.0, ..Strategy::default() };
        let stock = |short| Instrument { class: AssetClass::Stock, short, ..instrument(0.0, 0.0) };
        let tested = |short| run(&falling, Plan::from(&strategy), &stock(short), Timeframe::D1, 20);
        assert!(tested(None).trades.is_empty());
        let allowed = tested(Some(true));
        assert_eq!(allowed.trades[0].side, Stance::Short);
        assert!(allowed.stats.total_return_pct > 0.0);
    }

    #[test]
    fn too_little_to_run_gives_nothing() {
        let s = bars(&[(1.0, 1.0)]);
        assert_eq!(run(&s, Plan::from(&Strategy::default()), &instrument(0.0, 0.0), Timeframe::D1, 0), Report::default());
    }
}
