//! Scheduled economic news, and the blackout around it in which no new position is recommended.

use crate::market::{AssetClass, Instrument};
use chrono::{Datelike, NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};

/// As Forex Factory rates them: red, orange, yellow, and bank holidays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Impact {
    High,
    Medium,
    Low,
    Holiday,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub title: String,
    /// The currency it moves, such as "USD".
    pub currency: String,
    pub impact: Impact,
    /// UTC.
    pub time: NaiveDateTime,
}

/// One week of events, as it was when downloaded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    pub fetched_at: NaiveDateTime,
    pub events: Vec<Event>,
}

impl Calendar {
    /// Whether it still says something about `now`: under a day old and from the same week, which starts on Sunday.
    pub fn covers(&self, now: NaiveDateTime) -> bool {
        let week = |t: NaiveDateTime| t.date() - TimeDelta::days(i64::from(t.weekday().num_days_from_sunday()));
        now - self.fetched_at < TimeDelta::hours(24) && week(now) == week(self.fetched_at)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NewsGuard {
    pub enabled: bool,
    pub minutes_before: u32,
    pub minutes_after: u32,
    pub impacts: Vec<Impact>,
}

impl Default for NewsGuard {
    fn default() -> Self {
        Self { enabled: true, minutes_before: 30, minutes_after: 30, impacts: vec![Impact::High, Impact::Medium] }
    }
}

/// A stretch of time around one event.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Window {
    pub from: NaiveDateTime,
    pub to: NaiveDateTime,
    pub event: Event,
    /// False for events that are only shown.
    pub blocks: bool,
}

/// The currencies whose news moves an instrument. Shares are taken to be priced in US dollars.
pub fn currencies_of(instrument: &Instrument) -> Vec<&str> {
    match (instrument.class, instrument.symbol.as_str().split_once('/')) {
        (AssetClass::Stock, _) | (_, None) => vec!["USD"],
        (_, Some((base, quote))) => vec![base, quote],
    }
}

impl NewsGuard {
    /// The windows that concern an instrument, in time order.
    pub fn windows(&self, events: &[Event], instrument: &Instrument) -> Vec<Window> {
        let currencies = currencies_of(instrument);
        let mut windows: Vec<Window> = events
            .iter()
            // Forex Factory uses "All" for events that move everything.
            .filter(|e| e.currency == "All" || currencies.contains(&e.currency.as_str()))
            .map(|e| Window {
                from: e.time - TimeDelta::minutes(i64::from(self.minutes_before)),
                to: e.time + TimeDelta::minutes(i64::from(self.minutes_after)),
                blocks: self.enabled && self.impacts.contains(&e.impact),
                event: e.clone(),
            })
            .collect();
        windows.sort_by_key(|w| w.from);
        windows
    }

    /// The blackout `at` falls in, if any. Windows that overlap count as one, so `to` is when trading is clear again.
    pub fn blackout(&self, events: &[Event], instrument: &Instrument, at: NaiveDateTime) -> Option<Window> {
        let mut blocking = self.windows(events, instrument).into_iter().filter(|w| w.blocks);
        let mut current = blocking.by_ref().find(|w| w.from <= at && at < w.to)?;
        for next in blocking {
            if next.from <= current.to {
                current.to = current.to.max(next.to);
            }
        }
        Some(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::{Costs, Symbol, fixtures::day};

    fn instrument(symbol: &str, class: AssetClass) -> Instrument {
        Instrument { symbol: Symbol::new(symbol).unwrap(), class, strategy: None, short: None, costs: Costs::default() }
    }

    fn event(currency: &str, impact: Impact, minute: i64) -> Event {
        Event { title: format!("{currency} {minute}"), currency: currency.into(), impact, time: day(10) + TimeDelta::minutes(minute) }
    }

    fn at(minute: i64) -> NaiveDateTime {
        day(10) + TimeDelta::minutes(minute)
    }

    #[test]
    fn a_pair_hears_both_currencies_and_a_share_the_dollar() {
        assert_eq!(currencies_of(&instrument("EUR/USD", AssetClass::Forex)), ["EUR", "USD"]);
        assert_eq!(currencies_of(&instrument("XAU/USD", AssetClass::Commodity)), ["XAU", "USD"]);
        assert_eq!(currencies_of(&instrument("AAPL", AssetClass::Stock)), ["USD"]);
    }

    #[test]
    fn overlapping_windows_run_together_and_yellow_only_shows() {
        let pair = instrument("EUR/USD", AssetClass::Forex);
        let events = [
            event("USD", Impact::High, 60),
            event("EUR", Impact::Medium, 100),
            event("USD", Impact::Low, 300),
            event("JPY", Impact::High, 60),
        ];
        let guard = NewsGuard::default();
        assert_eq!(guard.windows(&events, &pair).len(), 3);
        assert_eq!(guard.blackout(&events, &pair, at(29)), None);
        assert_eq!(guard.blackout(&events, &pair, at(30)).unwrap().to, at(130));
        assert_eq!(guard.blackout(&events, &pair, at(130)), None);
        assert_eq!(guard.blackout(&events, &pair, at(300)), None);
        let yellow = NewsGuard { impacts: vec![Impact::Low], ..guard.clone() };
        assert!(yellow.blackout(&events, &pair, at(300)).is_some());
        let off = NewsGuard { enabled: false, ..guard };
        assert_eq!(off.blackout(&events, &pair, at(60)), None);
    }

    #[test]
    fn a_calendar_goes_stale() {
        // day(10) may be any weekday; take the Wednesday after it.
        let wednesday = day(10) + TimeDelta::days(i64::from((9 - day(10).weekday().num_days_from_sunday()) % 7 + 1));
        let calendar = Calendar { fetched_at: wednesday, events: vec![] };
        assert!(calendar.covers(wednesday + TimeDelta::hours(23)));
        assert!(!calendar.covers(wednesday + TimeDelta::hours(25)));
        let saturday_night = Calendar { fetched_at: wednesday + TimeDelta::days(3) + TimeDelta::hours(23), events: vec![] };
        assert!(!saturday_night.covers(saturday_night.fetched_at + TimeDelta::hours(2)));
    }
}
