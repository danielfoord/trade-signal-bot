//! The weekly calendar that Forex Factory exports. It allows two downloads in five minutes and changes hourly.

use crate::http::{client, failed};
use chrono::DateTime;
use serde::Deserialize;
use signaldesk_application::{PortError, ports::CalendarFeed};
use signaldesk_domain::calendar::{Event, Impact};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// A failure is remembered this long, so that every screen that asks doesn't use up the allowance.
const WAIT_AFTER_FAILURE: Duration = Duration::from_secs(5 * 60);

pub struct ForexFactory {
    url: String,
    failure: Mutex<Option<(Instant, PortError)>>,
}

impl ForexFactory {
    fn at(url: impl Into<String>) -> Self {
        Self { url: url.into(), failure: Mutex::new(None) }
    }

    fn download(&self) -> Result<Vec<Event>, PortError> {
        let rows: Vec<Row> = client(20)?
            .get(&self.url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| failed("calendar", e))?
            .json()
            // A "request denied" page comes as HTML with a 200.
            .map_err(|e| failed("calendar", e))?;
        rows.into_iter().map(event).collect()
    }
}

impl Default for ForexFactory {
    fn default() -> Self {
        Self::at("https://nfs.faireconomy.media/ff_calendar_thisweek.json")
    }
}

#[derive(Deserialize)]
struct Row {
    title: String,
    /// The currency, despite the name.
    country: String,
    date: String,
    impact: String,
}

fn event(row: Row) -> Result<Event, PortError> {
    let impact = match row.impact.as_str() {
        "High" => Impact::High,
        "Medium" => Impact::Medium,
        "Low" => Impact::Low,
        "Holiday" => Impact::Holiday,
        // Better to say the calendar can't be read than to let an event through unrated.
        other => return Err(PortError(format!("calendar: unknown impact {other:?}"))),
    };
    let time = DateTime::parse_from_rfc3339(&row.date).map_err(|e| PortError(format!("calendar: bad date {:?}: {e}", row.date)))?;
    Ok(Event { title: row.title, currency: row.country, impact, time: time.naive_utc() })
}

impl CalendarFeed for ForexFactory {
    fn fetch(&self) -> Result<Vec<Event>, PortError> {
        // Holding the lock while downloading also keeps two screens from asking at once.
        let mut failure = self.failure.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((when, error)) = &*failure
            && when.elapsed() < WAIT_AFTER_FAILURE
        {
            return Err(error.clone());
        }
        let result = self.download();
        *failure = result.as_ref().err().map(|e| (Instant::now(), e.clone()));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server;

    fn fetch(status: u16, body: &str) -> Result<Vec<Event>, PortError> {
        let (url, _served) = server::once(status, body);
        ForexFactory::at(url).fetch()
    }

    #[test]
    fn times_come_out_as_utc() {
        let rows = ["High", "Medium", "Low", "Holiday"]
            .map(|i| format!(r#"{{"title":"CPI","country":"USD","date":"2026-12-21T06:00:00-05:00","impact":"{i}","forecast":""}}"#));
        let events = fetch(200, &format!("[{}]", rows.join(","))).unwrap();
        assert_eq!(events.len(), 4);
        assert_eq!(events[0].time.to_string(), "2026-12-21 11:00:00");
    }

    #[test]
    fn a_failure_is_not_asked_about_again_at_once() {
        let (url, served) = server::once(429, "[]");
        let feed = ForexFactory::at(url);
        let first = feed.fetch().unwrap_err();
        served.join().unwrap();
        // The server has gone: asking it again would fail differently.
        assert_eq!(feed.fetch().unwrap_err(), first);
    }

    #[test]
    fn anything_else_is_an_error() {
        assert!(fetch(200, "<!DOCTYPE html>Request Denied").is_err());
        assert!(fetch(429, "[]").is_err());
        assert!(fetch(200, r#"[{"title":"t","country":"USD","date":"soon","impact":"High"}]"#).is_err());
        assert!(fetch(200, r#"[{"title":"t","country":"USD","date":"2026-12-21T06:00:00Z","impact":"Huge"}]"#).is_err());
    }
}
