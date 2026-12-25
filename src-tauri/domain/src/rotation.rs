//! Monthly rotation: a few funds are ranked by how much they have risen, and the best are held for a month. What it says for
//! this month and what its backtest did come from the same [`decide`].

use crate::{
    DomainError,
    backtest::{Point, yearly_pct},
    market::{Series, Symbol, Timeframe},
    portable::session::{day_of, session_length},
};
use chrono::{Datelike, Days, Months, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The score is the mean of the returns over so many candles: about 3, 6 and 12 months.
const LOOKS_BACK: [usize; 3] = [63, 126, 252];
/// A member is only held above its average of so many closes.
const TREND: usize = 200;

/// What the user chooses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rotation {
    /// Keep a record of it, and tell the user when a month begins.
    pub on: bool,
    /// How many are held at once, each with an equal share.
    pub hold: usize,
    /// For each trade, in hundredths of a percent.
    pub cost_bps: f64,
    /// The first is also what it is compared with.
    pub symbols: Vec<Symbol>,
}

impl Default for Rotation {
    fn default() -> Self {
        let symbols = ["SPY", "QQQ", "IWM", "EFA", "EEM", "TLT", "GLD", "DBC", "VNQ"];
        Self { on: false, hold: 3, cost_bps: 10.0, symbols: symbols.map(|s| Symbol::new(s).expect("a fixed symbol")).to_vec() }
    }
}

impl Rotation {
    pub fn validate(&self) -> Result<(), DomainError> {
        let fail = |why: &str| Err(DomainError::InvalidSettings(format!("rotation: {why}")));
        if !(2..=20).contains(&self.symbols.len()) || self.symbols.iter().collect::<HashSet<_>>().len() != self.symbols.len() {
            return fail("it needs 2 to 20 different funds");
        }
        if !(1..=self.symbols.len()).contains(&self.hold) {
            return fail("it holds at least 1 fund, and no more than it has");
        }
        if !(0.0..=1000.0).contains(&self.cost_bps) {
            return fail("costs run from 0 to 1000");
        }
        Ok(())
    }
}

pub type Members = BTreeMap<Symbol, Series>;

/// How one member did when it was ranked.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Rank {
    pub symbol: Symbol,
    /// The mean of its returns, in percent. None without a year of candles.
    pub score_pct: Option<f64>,
    /// Whether it closed above its long average.
    pub rising: bool,
    pub held: bool,
}

/// The first day of a time's month.
pub fn month_of(time: NaiveDateTime) -> NaiveDate {
    time.date().with_day(1).expect("every month has a first day")
}

pub fn month_before(month: NaiveDate) -> NaiveDate {
    month - Months::new(1)
}

/// Ranks the members by the candles before `month`, best first. The best `hold` that have risen are held, but for those under
/// their long average: their share stays in cash.
pub fn decide(members: &Members, symbols: &[Symbol], hold: usize, month: NaiveDate) -> Vec<Rank> {
    let mut ranks: Vec<Rank> = symbols
        .iter()
        .map(|symbol| {
            let candles = members.get(symbol).map_or(&[][..], Series::candles);
            let before = &candles[..candles.partition_point(|c| c.time.date() < month)];
            let n = before.len();
            let longest = LOOKS_BACK[LOOKS_BACK.len() - 1];
            if n <= longest {
                return Rank { symbol: symbol.clone(), score_pct: None, rising: false, held: false };
            }
            let last = before[n - 1].close;
            let score = LOOKS_BACK.iter().map(|back| last / before[n - 1 - back].close - 1.0).sum::<f64>() / LOOKS_BACK.len() as f64;
            let average = before[n - TREND..].iter().map(|c| c.close).sum::<f64>() / TREND as f64;
            Rank { symbol: symbol.clone(), score_pct: Some(score * 100.0), rising: last > average, held: false }
        })
        .collect();
    let score = |r: &Rank| r.score_pct.unwrap_or(f64::NEG_INFINITY);
    ranks.sort_by(|a, b| score(b).total_cmp(&score(a)));
    for rank in ranks.iter_mut().take(hold) {
        rank.held = rank.rising && score(rank) > 0.0;
    }
    ranks
}

pub fn held(ranks: &[Rank]) -> Vec<Symbol> {
    ranks.iter().filter(|r| r.held).map(|r| r.symbol.clone()).collect()
}

/// The last day of trading in New York before `day`.
fn trading_day_before(day: NaiveDate) -> NaiveDate {
    let open = |d: &NaiveDate| session_length(day_of(d.year(), d.month() as i32, d.day() as i32)) > 0;
    (1..=14).map(|back| day - Days::new(back)).find(open).unwrap_or(day)
}

/// Whether the candles reach the last trading day that is over.
pub fn is_current(series: &Series, now: NaiveDateTime) -> bool {
    // A daily candle has closed once its day has ended.
    let due = trading_day_before((now - Timeframe::D1.duration()).date() + Days::new(1));
    series.last().is_some_and(|c| c.time.date() >= due)
}

/// Whether the candles reach the end of the month before, so that this month can be decided.
pub fn is_decidable(series: &Series, month: NaiveDate) -> bool {
    let due = trading_day_before(month);
    series.last().is_some_and(|c| c.time.date() >= due)
}

/// What was said at the time for one month. Only these count as a result, not a backtest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Its first day.
    pub month: NaiveDate,
    pub at: NaiveDateTime,
    /// The shares: those not in `held` are in cash.
    pub shares: usize,
    pub held: Vec<Symbol>,
}

impl Entry {
    /// The first day at whose open it could have been followed.
    fn from(&self) -> NaiveDate {
        // New York opens at 13:30 UTC in summer and an hour later in winter.
        let opens = self.at.date().and_hms_opt(13, 30, 0).expect("a time of day");
        self.month.max(if self.at < opens { self.at.date() } else { self.at.date() + Days::new(1) })
    }
}

/// One month as it went.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Month {
    pub month: NaiveDate,
    pub held: Vec<Symbol>,
    pub shares: usize,
    /// After costs.
    pub return_pct: f64,
}

/// How it went from its first trade on, against holding the first member.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Track {
    pub from: Option<NaiveDate>,
    pub total_pct: f64,
    pub yearly_pct: f64,
    pub worst_drop_pct: f64,
    /// The same for holding the first member throughout.
    pub hold_total_pct: f64,
    pub hold_yearly_pct: f64,
    pub hold_worst_drop_pct: f64,
    pub months: Vec<Month>,
    pub curve: Vec<Point>,
}

/// From a day on, equal shares of these.
struct Share {
    from: NaiveDate,
    month: NaiveDate,
    shares: usize,
    held: Vec<Symbol>,
}

/// The result of trading at the first open of each. Every member's money is levelled then, and costs are paid on what changes hands.
fn follow(members: &Members, shares: Vec<Share>, against: &Symbol, cost_bps: f64) -> Track {
    let Some(first) = shares.first().map(|s| s.from) else { return Track::default() };
    let days: BTreeSet<NaiveDate> = members.values().flat_map(|s| s.candles()).map(|c| c.time.date()).filter(|d| *d >= first).collect();
    let mut next = shares.into_iter().peekable();
    let mut at: BTreeMap<&Symbol, usize> =
        members.iter().map(|(symbol, s)| (symbol, s.candles().partition_point(|c| c.time.date() < first))).collect();
    let (mut cash, mut owned) = (1.0_f64, BTreeMap::<Symbol, f64>::new());
    let mut units = None;
    let (mut peak, mut hold_peak, mut started) = (1.0_f64, 1.0_f64, 1.0_f64);
    let mut result = Track { from: days.first().copied(), ..Track::default() };
    for day in days {
        // The open of the day, or the last close where there was no trading.
        let open = |symbol: &Symbol| {
            let (i, candles) = (*at.get(symbol)?, members.get(symbol)?.candles());
            candles.get(i).filter(|c| c.time.date() == day).map(|c| c.open).or_else(|| Some(candles.get(i.checked_sub(1)?)?.close))
        };
        if units.is_none() {
            units = open(against).map(|price| 1.0 / price);
        }
        let mut due = None;
        while let Some(share) = next.next_if(|s| s.from <= day) {
            due = Some(share);
        }
        if let Some(share) = due {
            let worth = cash + owned.iter().filter_map(|(s, n)| Some(n * open(s)?)).sum::<f64>();
            if let Some(month) = result.months.last_mut() {
                month.return_pct = (worth / started - 1.0) * 100.0;
            }
            started = worth;
            let wanted: BTreeMap<Symbol, f64> =
                share.held.iter().filter_map(|s| Some((s.clone(), worth / share.shares as f64 / open(s)?))).collect();
            let symbols: BTreeSet<&Symbol> = owned.keys().chain(wanted.keys()).collect();
            let amount = |of: &BTreeMap<Symbol, f64>, s: &Symbol| of.get(s).copied().unwrap_or(0.0);
            let traded: f64 = symbols.into_iter().filter_map(|s| Some((amount(&wanted, s) - amount(&owned, s)).abs() * open(s)?)).sum();
            let spent: f64 = wanted.iter().filter_map(|(s, n)| Some(n * open(s)?)).sum();
            cash = worth - spent - traded * cost_bps / 10_000.0;
            owned = wanted;
            result.months.push(Month { month: share.month, held: share.held, shares: share.shares, return_pct: 0.0 });
        }
        for (symbol, i) in &mut at {
            if members[*symbol].candles().get(*i).is_some_and(|c| c.time.date() == day) {
                *i += 1;
            }
        }
        let close = |symbol: &Symbol| Some(members.get(symbol)?.candles().get(at.get(symbol)?.checked_sub(1)?)?.close);
        let worth = cash + owned.iter().filter_map(|(s, n)| Some(n * close(s)?)).sum::<f64>();
        let hold = units.and_then(|n| Some(n * close(against)?)).unwrap_or(1.0);
        peak = peak.max(worth);
        hold_peak = hold_peak.max(hold);
        result.worst_drop_pct = result.worst_drop_pct.max((1.0 - worth / peak) * 100.0);
        result.hold_worst_drop_pct = result.hold_worst_drop_pct.max((1.0 - hold / hold_peak) * 100.0);
        if let Some(month) = result.months.last_mut() {
            month.return_pct = (worth / started - 1.0) * 100.0;
        }
        result.curve.push(Point {
            time: day.into(),
            strategy_pct: (worth - 1.0) * 100.0,
            buy_hold_pct: (hold - 1.0) * 100.0,
            drawdown_pct: (1.0 - worth / peak) * 100.0,
        });
    }
    if let Some(last) = result.curve.last() {
        let years = result.curve.len() as f64 / 252.0;
        (result.total_pct, result.hold_total_pct) = (last.strategy_pct, last.buy_hold_pct);
        result.yearly_pct = yearly_pct(1.0 + result.total_pct / 100.0, years);
        result.hold_yearly_pct = yearly_pct(1.0 + result.hold_total_pct / 100.0, years);
    }
    result
}

/// What it would have done, from the first month that the first member can be ranked in.
pub fn backtest(members: &Members, rotation: &Rotation) -> Track {
    let Some(against) = rotation.symbols.first() else { return Track::default() };
    let candles = members.get(against).map_or(&[][..], Series::candles);
    let Some(ready) = candles.get(LOOKS_BACK[LOOKS_BACK.len() - 1]) else { return Track::default() };
    let last = candles[candles.len() - 1].time;
    let first = month_of(ready.time) + Months::new(1);
    let shares = (0..)
        .map(|n| first + Months::new(n))
        .take_while(|month| *month <= last.date())
        .map(|month| Share {
            from: month,
            month,
            shares: rotation.hold,
            held: held(&decide(members, &rotation.symbols, rotation.hold, month)),
        })
        .collect();
    follow(members, shares, against, rotation.cost_bps)
}

/// What came of what was said at the time.
pub fn outcome(members: &Members, entries: &[Entry], rotation: &Rotation) -> Track {
    let Some(against) = rotation.symbols.first() else { return Track::default() };
    let shares = entries.iter().map(|e| Share { from: e.from(), month: e.month, shares: e.shares.max(1), held: e.held.clone() }).collect();
    follow(members, shares, against, rotation.cost_bps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::Candle;

    fn symbol(name: &str) -> Symbol {
        Symbol::new(name).unwrap()
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    /// Weekday candles from 2 January 2023 that change by so much a day, and by `later` from a day on.
    fn moving(daily: f64, count: usize, from: NaiveDate, later: f64) -> Series {
        let days = date(2023, 1, 2).iter_days().filter(|d| d.weekday().number_from_monday() < 6).take(count);
        let mut price = 100.0;
        Series::new(
            days.map(|d| {
                let open = price;
                price *= 1.0 + if d >= from { later } else { daily };
                Candle::new(d.into(), open, open.max(price), open.min(price), price).unwrap()
            })
            .collect(),
        )
    }

    fn steady(daily: f64, count: usize) -> Series {
        moving(daily, count, NaiveDate::MAX, 0.0)
    }

    fn rotation(names: &[&str], hold: usize) -> Rotation {
        Rotation { on: true, hold, cost_bps: 0.0, symbols: names.iter().map(|n| symbol(n)).collect() }
    }

    #[test]
    fn the_best_that_rise_are_held_and_the_rest_is_cash() {
        let turned = moving(0.006, 600, date(2024, 4, 1), -0.005);
        let members: Members = [
            ("A", steady(0.001, 600)),
            ("B", steady(0.0005, 600)),
            ("DOWN", steady(-0.001, 600)),
            ("NEW", steady(0.01, 200)),
            ("TURNED", turned),
        ]
        .map(|(n, s)| (symbol(n), s))
        .into();
        let names = ["B", "DOWN", "A", "NEW", "TURNED"].map(symbol);
        let ranks = decide(&members, &names, 3, date(2024, 7, 1));
        // TURNED has risen most over the year, but is under its average: its share isn't handed on.
        assert_eq!(ranks.iter().map(|r| r.symbol.as_str()).collect::<Vec<_>>(), ["TURNED", "A", "B", "DOWN", "NEW"]);
        assert_eq!(held(&ranks), ["A", "B"].map(symbol));
        assert!(!ranks[0].rising && ranks[0].score_pct > ranks[1].score_pct);
        assert_eq!(ranks[4].score_pct, None);
        // With room for all, one that has fallen isn't held.
        assert_eq!(held(&decide(&members, &names, 5, date(2024, 7, 1))), ["A", "B"].map(symbol));
    }

    #[test]
    fn a_month_is_decided_by_what_came_before_it() {
        let month = date(2024, 9, 2).with_day(1).unwrap();
        let names = ["A", "B"].map(symbol);
        let of = |later| -> Members { [(symbol("A"), moving(0.001, 600, month, later)), (symbol("B"), steady(0.0005, 600))].into() };
        assert_eq!(decide(&of(0.05), &names, 1, month), decide(&of(-0.05), &names, 1, month));
        assert_ne!(decide(&of(0.05), &names, 1, date(2024, 11, 1)), decide(&of(-0.05), &names, 1, date(2024, 11, 1)));
    }

    #[test]
    fn a_backtest_buys_at_the_first_open_and_pays_for_what_it_trades() {
        let members: Members = [(symbol("A"), steady(0.001, 520)), (symbol("B"), steady(-0.001, 520))].into();
        let one = backtest(&members, &rotation(&["A", "B"], 1));
        // One share, all of it in A, so it does as A does.
        assert_eq!(one.from, Some(date(2024, 1, 1)));
        assert!((one.total_pct - one.hold_total_pct).abs() < 1e-9 && one.total_pct > 25.0);
        assert_eq!((one.months[0].month, one.months[0].held.clone()), (date(2024, 1, 1), vec![symbol("A")]));
        let whole: f64 = one.months.iter().map(|m| 1.0 + m.return_pct / 100.0).product();
        assert!((whole - 1.0 - one.total_pct / 100.0).abs() < 1e-9);
        assert!(one.curve.iter().all(|p| p.drawdown_pct >= 0.0));
        // The second share finds nothing that rises.
        let two = backtest(&members, &rotation(&["A", "B"], 2));
        assert!(two.total_pct < one.total_pct * 0.6);
        let paid = backtest(&members, &Rotation { cost_bps: 100.0, ..rotation(&["A", "B"], 1) });
        assert!((one.total_pct - paid.total_pct - (1.0 + one.total_pct / 100.0)).abs() < 0.02, "{} {}", one.total_pct, paid.total_pct);
        assert_eq!(backtest(&members, &rotation(&["C", "A"], 1)), Track::default());
    }

    #[test]
    fn only_what_was_said_in_time_counts() {
        let members: Members = [(symbol("A"), steady(0.001, 600)), (symbol("B"), steady(0.002, 600))].into();
        let entry = |month, at: NaiveDate, hour, name: &str| Entry {
            month,
            at: at.and_hms_opt(hour, 0, 0).unwrap(),
            shares: 1,
            held: vec![symbol(name)],
        };
        // Turned on in the middle of a month, after the open: it counts from the next day.
        let late = entry(date(2024, 3, 1), date(2024, 3, 12), 20, "A");
        let done = outcome(&members, &[late.clone(), entry(date(2024, 4, 1), date(2024, 4, 1), 2, "B")], &rotation(&["A", "B"], 1));
        assert_eq!(done.from, Some(date(2024, 3, 13)));
        assert_eq!(done.months.iter().map(|m| m.month.month()).collect::<Vec<_>>(), [3, 4]);
        assert!((done.months[0].return_pct - (1.001_f64.powi(13) - 1.0) * 100.0).abs() < 1e-9, "{}", done.months[0].return_pct);
        assert_eq!(outcome(&members, &[], &rotation(&["A", "B"], 1)), Track::default());
        // Before there is a candle to trade at, there is no result.
        let ahead = outcome(&members, &[Entry { month: date(2027, 1, 1), ..late }], &rotation(&["A", "B"], 1));
        assert_eq!((ahead.from, ahead.months.len()), (None, 0));
    }

    #[test]
    fn candles_are_due_by_the_exchanges_own_calendar() {
        let until = |d: NaiveDate| Series::new(vec![Candle::new(d.into(), 1.0, 1.0, 1.0, 1.0).unwrap()]);
        let at = |d: NaiveDate, hour| d.and_hms_opt(hour, 0, 0).unwrap();
        // Thursday 24 December 2026 is a half day, Friday is Christmas.
        let eve = until(date(2026, 12, 24));
        assert!(is_current(&eve, at(date(2026, 12, 28), 15)) && !is_current(&eve, at(date(2026, 12, 29), 0)));
        assert!(!is_current(&until(date(2026, 12, 23)), at(date(2026, 12, 25), 0)));
        assert!(is_current(&until(date(2026, 12, 23)), at(date(2026, 12, 24), 23)));
        assert!(!is_decidable(&eve, date(2027, 1, 1)) && is_decidable(&until(date(2026, 12, 31)), date(2027, 1, 1)));
        // May 2026 ends on a Sunday.
        assert!(is_decidable(&until(date(2026, 5, 29)), date(2026, 6, 1)) && !is_decidable(&until(date(2026, 5, 28)), date(2026, 6, 1)));
        assert!(!is_current(&Series::default(), at(date(2026, 12, 28), 15)));
    }

    #[test]
    fn its_settings_have_to_make_sense() {
        assert_eq!(Rotation::default().validate(), Ok(()));
        for wrong in [rotation(&["A"], 1), rotation(&["A", "A"], 1), rotation(&["A", "B"], 3), rotation(&["A", "B"], 0)] {
            assert!(wrong.validate().is_err(), "{wrong:?}");
        }
        assert!(Rotation { cost_bps: f64::NAN, ..Rotation::default() }.validate().is_err());
    }
}
