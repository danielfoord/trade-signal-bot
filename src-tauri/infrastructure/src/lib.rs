//! The real things behind the application's ports.

mod ant;
mod calendar;
mod claude;
mod files;
mod http;
mod keychain;
mod mql5;
mod sample;
mod scripts;
mod twelve_data;
mod webhook;

#[cfg(test)]
mod server;

pub use ant::Ant;
pub use calendar::ForexFactory;
pub use claude::Anthropic;
pub use files::{CsvCandles, JsonCalendar, JsonSentiments, JsonlJournal, JsonlRotation, TomlSettings};
pub use keychain::{Keychain, Vault};
pub use mql5::{Mql5, indicator};
pub use sample::Sample;
pub use scripts::Rhai;
pub use twelve_data::TwelveData;
pub use webhook::HttpWebhook;

use chrono::{NaiveDateTime, Utc};
use signaldesk_application::{Desk, ports::Clock};
use std::path::{Path, PathBuf};

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> NaiveDateTime {
        Utc::now().naive_utc()
    }
}

/// Where the user looks for files.
fn downloads() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join("Downloads")).filter(|folder| folder.is_dir())
}

/// The application with its real adapters, keeping everything in `folder`.
pub fn desk(folder: &Path) -> Desk {
    Desk {
        settings: Box::new(TomlSettings::new(folder.join("settings.toml"))),
        candles: Box::new(CsvCandles::new(folder.join("candles"))),
        journal: Box::new(JsonlJournal::new(folder.join("journal.jsonl"))),
        secrets: Box::new(Keychain::system()),
        account: Box::new(Ant::new(folder.join("ant"))),
        market: Box::new(TwelveData::default()),
        claude: Box::new(Anthropic::default()),
        webhook: Box::new(HttpWebhook),
        sample: Box::new(Sample),
        clock: Box::new(SystemClock),
        sentiments: Box::new(JsonSentiments::new(folder.join("sentiment"))),
        calendar_feed: Box::new(ForexFactory::default()),
        calendar_store: Box::new(JsonCalendar::new(folder.join("calendar.json"))),
        exporter: Box::new(Mql5::new(downloads().unwrap_or_else(|| folder.join("exports")))),
        scripts: Box::new(Rhai),
        rotation_candles: Box::new(CsvCandles::new(folder.join("rotation"))),
        rotation_journal: Box::new(JsonlRotation::new(folder.join("rotation.jsonl"))),
    }
}

#[cfg(test)]
pub(crate) fn scratch(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("signaldesk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}
