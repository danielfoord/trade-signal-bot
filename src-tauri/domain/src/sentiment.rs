//! How the news leans on an instrument, as Claude read it. It informs a review; it never makes a trade.

use crate::{market::Symbol, review::Confidence};
use chrono::{NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Bullish,
    Neutral,
    Bearish,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub headline: String,
    pub url: String,
    pub leaning: Mood,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sentiment {
    pub symbol: Symbol,
    /// When the news was read.
    pub at: NaiveDateTime,
    pub mood: Mood,
    pub confidence: Confidence,
    pub summary: String,
    pub drivers: Vec<Driver>,
}

/// News older than this is read again.
pub const HOURS_KEPT: i64 = 4;
/// Drivers kept from one reading.
pub const MOST_DRIVERS: usize = 8;

impl Sentiment {
    pub fn is_current(&self, now: NaiveDateTime) -> bool {
        now - self.at < TimeDelta::hours(HOURS_KEPT)
    }

    /// Keeps only secure web links, and not too many of them.
    pub fn tidied(mut self) -> Self {
        self.drivers.retain(|d| d.url.starts_with("https://"));
        self.drivers.truncate(MOST_DRIVERS);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::fixtures::day;

    #[test]
    fn it_expires_and_drops_bad_links() {
        let driver = |url: &str| Driver { headline: "h".into(), url: url.into(), leaning: Mood::Neutral };
        let mut drivers = vec![driver("javascript:alert(1)"), driver("http://x")];
        drivers.extend((0..10).map(|_| driver("https://x")));
        let read = Sentiment {
            symbol: Symbol::new("AAPL").unwrap(),
            at: day(1),
            mood: Mood::Neutral,
            confidence: Confidence::Low,
            summary: String::new(),
            drivers,
        }
        .tidied();
        assert_eq!(read.drivers.len(), MOST_DRIVERS);
        assert!(read.drivers.iter().all(|d| d.url == "https://x"));
        assert!(read.is_current(day(1) + TimeDelta::hours(3)));
        assert!(!read.is_current(day(1) + TimeDelta::hours(4)));
    }
}
