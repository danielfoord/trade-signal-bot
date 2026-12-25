//! The monthly rotation: what to hold, what it did, and the record of what was said. Claude and the news have no say in it.

use crate::{AppError, Desk, PortError, ports::Secret};
use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;
use signaldesk_domain::{
    market::{AssetClass, Costs, Instrument, Series, Symbol, Timeframe},
    rotation::{self, Entry, Members, Rank, Rotation, Track},
    settings::Settings,
};
use std::collections::BTreeSet;

/// The most that Twelve Data gives at once: about 20 years.
const HISTORY: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Move {
    Buy,
    Keep,
    Sell,
}

/// What this month asks for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub symbol: Symbol,
    #[serde(rename = "move")]
    pub what: Move,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RotationView {
    pub settings: Rotation,
    pub sample: bool,
    /// The first day of this month.
    pub month: NaiveDate,
    /// None while candles from before the month are missing.
    pub held: Option<Vec<Symbol>>,
    pub shares: usize,
    /// When this month was written into the record.
    pub recorded: Option<NaiveDateTime>,
    pub changes: Vec<Change>,
    /// How the funds stood when the month was decided, best first.
    pub ranks: Vec<Rank>,
    /// What next month would hold if it began after the last candle.
    pub ahead: Vec<Symbol>,
    pub last_candle: Option<NaiveDateTime>,
    /// Those with candles missing or behind.
    pub behind: Vec<Symbol>,
    pub backtest: Track,
    /// What came of the record.
    pub result: Track,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RotationUpdate {
    /// Funds whose candles are still behind. A data plan may only let through a few a minute.
    pub left: Vec<Symbol>,
    pub downloaded: usize,
    pub problems: Vec<(String, AppError)>,
    /// The month, if this was the time that it was written down.
    pub recorded: Option<Entry>,
}

/// The month in words, for a message or the terminal.
pub fn describe_rotation(entry: &Entry) -> String {
    let month = entry.month.format("%B %Y");
    let names = entry.held.iter().map(Symbol::to_string).collect::<Vec<_>>().join(", ");
    let cash = entry.shares.saturating_sub(entry.held.len());
    match (entry.held.is_empty(), cash) {
        (true, _) => format!("Rotation for {month}: hold cash"),
        (false, 0) => format!("Rotation for {month}: hold {names}, 1/{} each", entry.shares),
        (false, _) => format!("Rotation for {month}: hold {names}, 1/{} each, and {cash}/{} in cash", entry.shares, entry.shares),
    }
}

fn changes(before: &[Symbol], now: &[Symbol]) -> Vec<Change> {
    let sold = before.iter().filter(|s| !now.contains(s)).map(|s| Change { symbol: s.clone(), what: Move::Sell });
    let held = now.iter().map(|s| Change { symbol: s.clone(), what: if before.contains(s) { Move::Keep } else { Move::Buy } });
    sold.chain(held).collect()
}

impl Desk {
    fn fund(symbol: &Symbol, cost_bps: f64) -> Instrument {
        let costs = Costs { cost_bps, financing_bps: 0.0 };
        Instrument { symbol: symbol.clone(), class: AssetClass::Stock, strategy: None, short: None, costs }
    }

    /// The candles of the funds, and of those the record needs.
    fn members(&self, settings: &Settings, entries: &[Entry], now: NaiveDateTime) -> Result<Members, AppError> {
        let symbols: BTreeSet<&Symbol> = settings.rotation.symbols.iter().chain(entries.iter().flat_map(|e| &e.held)).collect();
        let load = |symbol: &Symbol| -> Result<Series, PortError> {
            if settings.sample_data {
                Ok(self.sample.series(symbol, Timeframe::D1, HISTORY, now))
            } else {
                self.rotation_candles.load(symbol, Timeframe::D1)
            }
        };
        let members = symbols.into_iter().map(|s| Ok((s.clone(), load(s)?.closed(Timeframe::D1, now))));
        Ok(members.collect::<Result<_, PortError>>()?)
    }

    pub fn rotation(&self) -> Result<RotationView, AppError> {
        let settings = self.settings()?;
        let now = self.clock.now();
        // Made-up candles have no record.
        let entries = if settings.sample_data { Vec::new() } else { self.rotation_journal.read()? };
        let members = self.members(&settings, &entries, now)?;
        let rotation = settings.rotation;
        let month = rotation::month_of(now);
        let decide = |month| rotation::decide(&members, &rotation.symbols, rotation.hold, month);
        let decidable = rotation.symbols.iter().all(|s| rotation::is_decidable(&members[s], month));
        let recorded = entries.iter().position(|e| e.month == month).filter(|_| rotation.on);
        let (held, shares, before) = match recorded {
            // The record stands, whatever was changed since.
            Some(i) => {
                let before = i.checked_sub(1).map_or_else(Vec::new, |i| entries[i].held.clone());
                (Some(entries[i].held.clone()), entries[i].shares, before)
            }
            None => {
                let held = decidable.then(|| rotation::held(&decide(month)));
                (held, rotation.hold, rotation::held(&decide(rotation::month_before(month))))
            }
        };
        Ok(RotationView {
            sample: settings.sample_data,
            month,
            changes: held.as_deref().map(|held| changes(&before, held)).unwrap_or_default(),
            held,
            shares,
            recorded: recorded.map(|i| entries[i].at),
            ranks: decide(month),
            ahead: rotation::held(&decide(NaiveDate::MAX)),
            last_candle: rotation.symbols.iter().filter_map(|s| members[s].last()).map(|c| c.time).max(),
            behind: rotation.symbols.iter().filter(|s| !rotation::is_current(&members[s], now)).cloned().collect(),
            backtest: rotation::backtest(&members, &rotation),
            result: rotation::outcome(&members, &entries, &rotation),
            settings: rotation,
        })
    }

    /// Whether this month still has to be written down.
    pub fn rotation_is_due(&self) -> Result<bool, AppError> {
        let settings = self.settings()?;
        let month = rotation::month_of(self.clock.now());
        Ok(settings.rotation.on && !settings.sample_data && !self.rotation_journal.read()?.iter().any(|e| e.month == month))
    }

    /// Downloads the candles that are behind, and writes the month down once all of them are there.
    pub fn update_rotation(&self) -> Result<RotationUpdate, AppError> {
        let settings = self.settings()?;
        let mut update = RotationUpdate::default();
        if settings.sample_data {
            return Ok(update);
        }
        let now = self.clock.now();
        let entries = self.rotation_journal.read()?;
        let rotation = &settings.rotation;
        // What was held last also has to be valued, even if it is no longer among the funds.
        let last = entries.last().map(|e| e.held.as_slice()).unwrap_or_default();
        let wanted: Vec<&Symbol> = rotation.symbols.iter().chain(last.iter().filter(|s| !rotation.symbols.contains(s))).collect();
        for symbol in wanted {
            if rotation::is_current(&self.rotation_candles.load(symbol, Timeframe::D1)?, now) {
                continue;
            }
            let key = self.required(Secret::TwelveDataKey)?;
            // All of it again: a dividend changes every price before it.
            match self.market.fetch(&key, &Self::fund(symbol, rotation.cost_bps), Timeframe::D1, HISTORY) {
                Ok(candles) => {
                    let series = Series::new(candles).closed(Timeframe::D1, now);
                    if !rotation::is_current(&series, now) {
                        update.left.push(symbol.clone());
                    }
                    self.rotation_candles.save(symbol, Timeframe::D1, &series)?;
                    update.downloaded += 1;
                }
                Err(e) => {
                    update.left.push(symbol.clone());
                    update.problems.push((symbol.to_string(), e.into()));
                }
            }
        }
        let month = rotation::month_of(now);
        if rotation.on && !entries.iter().any(|e| e.month == month) {
            let members = self.members(&settings, &[], now)?;
            if rotation.symbols.iter().all(|s| rotation::is_decidable(&members[s], month)) {
                let held = rotation::held(&rotation::decide(&members, &rotation.symbols, rotation.hold, month));
                let entry = Entry { month, at: now, shares: rotation.hold, held };
                self.rotation_journal.append(&entry)?;
                if let Some(url) = self.secrets.get(Secret::WebhookUrl)?
                    && let Err(e) = self.webhook.send(&url, &describe_rotation(&entry))
                {
                    update.problems.push(("webhook".into(), e.into()));
                }
                update.recorded = Some(entry);
            }
        }
        Ok(update)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{World, desk};

    fn named(names: &[&str]) -> Vec<Symbol> {
        names.iter().map(|n| Symbol::new(*n).unwrap()).collect()
    }

    fn turned_on() -> (Desk, World) {
        let (desk, world) = desk(World::default());
        desk.set_secret(Secret::TwelveDataKey, "k").unwrap();
        let mut settings = desk.settings().unwrap();
        settings.rotation.on = true;
        desk.save_settings(&settings).unwrap();
        (desk, world)
    }

    #[test]
    fn a_month_is_written_down_once_all_the_candles_are_there_and_only_once() {
        let (desk, world) = turned_on();
        desk.set_secret(Secret::WebhookUrl, "https://hook").unwrap();
        assert!(desk.rotation_is_due().unwrap());
        assert_eq!((desk.rotation().unwrap().held, desk.rotation().unwrap().behind.len()), (None, 9));
        // A free plan lets 8 a minute through.
        world.allow_downloads(8);
        let first = desk.update_rotation().unwrap();
        assert_eq!((first.downloaded, first.left, first.problems.len(), first.recorded), (8, named(&["VNQ"]), 1, None));
        world.allow_downloads(8);
        let second = desk.update_rotation().unwrap();
        assert_eq!((second.downloaded, second.left.len()), (1, 0));
        let entry = second.recorded.unwrap();
        assert_eq!((entry.held.clone(), entry.shares), (named(&["GLD", "QQQ", "SPY"]), 3));
        assert!(!desk.rotation_is_due().unwrap());
        assert_eq!(world.sent(), [describe_rotation(&entry)]);
        assert_eq!(desk.update_rotation().unwrap(), RotationUpdate::default());
        assert_eq!(world.rotation_record(), [entry]);
        // The watchlist's candles are left alone.
        assert_eq!(world.stored(), 0);
    }

    #[test]
    fn a_record_stands_and_gives_a_result_and_the_changes_to_make() {
        let (desk, world) = turned_on();
        desk.update_rotation().unwrap();
        let view = desk.rotation().unwrap();
        assert!(view.changes.iter().all(|c| c.what == Move::Buy) && view.changes.len() == 3);
        assert_eq!((view.recorded.is_some(), view.result.months.len()), (true, 0));
        assert!(view.backtest.yearly_pct > 10.0 && view.backtest.months.len() > 40);
        // Other funds from now on: this month stays as it was said.
        let mut settings = desk.settings().unwrap();
        settings.rotation.symbols = named(&["SPY", "GLD", "TLT"]);
        settings.rotation.hold = 2;
        desk.save_settings(&settings).unwrap();
        assert_eq!(desk.rotation().unwrap().held, Some(named(&["GLD", "QQQ", "SPY"])));
        world.wait(30);
        assert!(desk.rotation_is_due().unwrap());
        // QQQ is still valued, though it is no longer among the funds.
        assert_eq!(desk.update_rotation().unwrap().downloaded, 4);
        let view = desk.rotation().unwrap();
        assert_eq!(view.held, Some(named(&["GLD", "SPY"])));
        assert_eq!(
            view.changes.iter().map(|c| (c.symbol.as_str(), c.what)).collect::<Vec<_>>(),
            [("QQQ", Move::Sell), ("GLD", Move::Keep), ("SPY", Move::Keep)]
        );
        // The new month counts from the first open after it was said.
        assert_eq!(view.result.months.len(), 1);
        world.wait(2);
        desk.update_rotation().unwrap();
        let view = desk.rotation().unwrap();
        assert_eq!(view.result.months.len(), 2);
        assert!(view.result.total_pct > 1.0, "{}", view.result.total_pct);
    }

    #[test]
    fn off_or_on_sample_data_nothing_is_written_down() {
        let (desk, world) = desk(World::default());
        desk.set_secret(Secret::TwelveDataKey, "k").unwrap();
        assert_eq!(desk.update_rotation().unwrap().downloaded, 9);
        // It can be looked at all the same.
        let view = desk.rotation().unwrap();
        assert_eq!((view.held.unwrap().len(), view.recorded), (3, None));
        assert!(view.changes.iter().all(|c| c.what == Move::Keep) && !desk.rotation_is_due().unwrap());
        let mut settings = desk.settings().unwrap();
        (settings.rotation.on, settings.sample_data) = (true, true);
        desk.save_settings(&settings).unwrap();
        world.wait(30);
        assert_eq!(desk.update_rotation().unwrap(), RotationUpdate::default());
        assert!(desk.rotation().unwrap().sample && !desk.rotation_is_due().unwrap());
        assert_eq!(world.rotation_record(), []);
    }

    #[test]
    fn a_month_is_said_in_words() {
        let entry = |held: &[&str]| Entry {
            month: NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            at: NaiveDateTime::default(),
            shares: 3,
            held: named(held),
        };
        assert_eq!(describe_rotation(&entry(&["SPY", "GLD"])), "Rotation for January 2027: hold SPY, GLD, 1/3 each, and 1/3 in cash");
        assert_eq!(describe_rotation(&entry(&["SPY", "GLD", "QQQ"])), "Rotation for January 2027: hold SPY, GLD, QQQ, 1/3 each");
        assert_eq!(describe_rotation(&entry(&[])), "Rotation for January 2027: hold cash");
    }
}
