//! Settings in TOML, candles in CSV, the journal one JSON line per signal.

use chrono::NaiveDateTime;
use serde::{Serialize, de::DeserializeOwned};
use signaldesk_application::{
    PortError,
    ports::{CalendarStore, CandleStore, Journal, RotationJournal, SentimentStore, SettingsStore},
};
use signaldesk_domain::{
    calendar::Calendar,
    market::{Candle, Series, Symbol, Timeframe},
    rotation::Entry,
    sentiment::Sentiment,
    settings::Settings,
    signal::Signal,
};
use std::{
    fs,
    io::{ErrorKind, Write},
    marker::PhantomData,
    path::{Path, PathBuf},
    sync::Mutex,
};

fn read(path: &Path) -> Result<Option<String>, PortError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(PortError(format!("can't read {}: {e}", path.display()))),
    }
}

/// Writes beside the file and then renames, so that a crash never leaves half a file.
fn replace(path: &Path, text: &str) -> Result<(), PortError> {
    let write = || {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let part = path.with_extension("part");
        fs::write(&part, text)?;
        fs::rename(&part, path)
    };
    write().map_err(|e: std::io::Error| PortError(format!("can't write {}: {e}", path.display())))
}

pub struct TomlSettings(PathBuf);

impl TomlSettings {
    pub fn new(path: PathBuf) -> Self {
        Self(path)
    }
}

impl SettingsStore for TomlSettings {
    fn load(&self) -> Result<Settings, PortError> {
        let Some(text) = read(&self.0)? else { return Ok(Settings::default()) };
        let bad = |e: &dyn std::fmt::Display| PortError(format!("{}: {e}", self.0.display()));
        let settings: Settings = toml::from_str(&text).map_err(|e| bad(&e))?;
        settings.validate().map_err(|e| bad(&e))?;
        Ok(settings)
    }

    fn save(&self, settings: &Settings) -> Result<(), PortError> {
        replace(&self.0, &toml::to_string_pretty(settings).map_err(|e| PortError(e.to_string()))?)
    }
}

const TIME: &str = "%Y-%m-%dT%H:%M:%S";

pub struct CsvCandles(PathBuf);

impl CsvCandles {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    fn path(&self, symbol: &Symbol, timeframe: Timeframe) -> PathBuf {
        // A symbol has a safe alphabet; only its slash has to go.
        self.0.join(format!("{}_{}.csv", symbol.as_str().replace('/', "-"), timeframe.name()))
    }
}

fn candle(line: &str) -> Option<Candle> {
    let mut fields = line.split(',');
    let time = NaiveDateTime::parse_from_str(fields.next()?, TIME).ok()?;
    let mut price = || fields.next()?.parse::<f64>().ok();
    let (open, high, low, close) = (price()?, price()?, price()?, price()?);
    // Files saved before volume was kept have no sixth column.
    let volume = fields.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    Candle::new(time, open, high, low, close).ok().map(|c| c.with_volume(volume))
}

impl CandleStore for CsvCandles {
    fn load(&self, symbol: &Symbol, timeframe: Timeframe) -> Result<Series, PortError> {
        let path = self.path(symbol, timeframe);
        let Some(text) = read(&path)? else { return Ok(Series::default()) };
        let candles = text
            .lines()
            .enumerate()
            .skip(1)
            .map(|(i, line)| candle(line).ok_or_else(|| PortError(format!("{}: bad line {}", path.display(), i + 1))))
            .collect::<Result<_, _>>()?;
        Ok(Series::new(candles))
    }

    fn save(&self, symbol: &Symbol, timeframe: Timeframe, series: &Series) -> Result<(), PortError> {
        let mut text = String::from("time,open,high,low,close,volume\n");
        for c in series.candles() {
            text += &format!("{},{},{},{},{},{}\n", c.time.format(TIME), c.open, c.high, c.low, c.close, c.volume);
        }
        replace(&self.path(symbol, timeframe), &text)
    }
}

/// One JSON value a line, only ever added to.
struct Lines<T> {
    path: PathBuf,
    /// The window and the scheduler may both want to write.
    lock: Mutex<()>,
    of: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned> Lines<T> {
    fn new(path: PathBuf) -> Self {
        Self { path, lock: Mutex::new(()), of: PhantomData }
    }

    fn read(&self) -> Result<Vec<T>, PortError> {
        let Some(text) = read(&self.path)? else { return Ok(Vec::new()) };
        text.lines()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty())
            .map(|(i, line)| serde_json::from_str(line).map_err(|e| PortError(format!("{}: line {}: {e}", self.path.display(), i + 1))))
            .collect()
    }

    fn append(&self, value: &T) -> Result<(), PortError> {
        let _held = self.lock.lock().map_err(|e| PortError(e.to_string()))?;
        let line = serde_json::to_string(value).map_err(|e| PortError(e.to_string()))?;
        let write = || {
            if let Some(folder) = self.path.parent() {
                fs::create_dir_all(folder)?;
            }
            writeln!(fs::OpenOptions::new().create(true).append(true).open(&self.path)?, "{line}")
        };
        write().map_err(|e: std::io::Error| PortError(format!("can't write {}: {e}", self.path.display())))
    }
}

pub struct JsonlJournal(Lines<Signal>);

impl JsonlJournal {
    pub fn new(path: PathBuf) -> Self {
        Self(Lines::new(path))
    }
}

impl Journal for JsonlJournal {
    fn read(&self) -> Result<Vec<Signal>, PortError> {
        self.0.read()
    }
    fn append(&self, signal: &Signal) -> Result<(), PortError> {
        self.0.append(signal)
    }
}

pub struct JsonlRotation(Lines<Entry>);

impl JsonlRotation {
    pub fn new(path: PathBuf) -> Self {
        Self(Lines::new(path))
    }
}

impl RotationJournal for JsonlRotation {
    fn read(&self) -> Result<Vec<Entry>, PortError> {
        self.0.read()
    }
    fn append(&self, entry: &Entry) -> Result<(), PortError> {
        self.0.append(entry)
    }
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, PortError> {
    read(path)?.map(|text| serde_json::from_str(&text).map_err(|e| PortError(format!("{}: {e}", path.display())))).transpose()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), PortError> {
    replace(path, &serde_json::to_string(value).map_err(|e| PortError(e.to_string()))?)
}

pub struct JsonCalendar(PathBuf);

impl JsonCalendar {
    pub fn new(path: PathBuf) -> Self {
        Self(path)
    }
}

impl CalendarStore for JsonCalendar {
    fn load(&self) -> Result<Option<Calendar>, PortError> {
        read_json(&self.0)
    }
    fn save(&self, calendar: &Calendar) -> Result<(), PortError> {
        write_json(&self.0, calendar)
    }
}

/// One file for each symbol's last reading.
pub struct JsonSentiments(PathBuf);

impl JsonSentiments {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    fn path(&self, symbol: &Symbol) -> PathBuf {
        self.0.join(format!("{}.json", symbol.as_str().replace('/', "-")))
    }
}

impl SentimentStore for JsonSentiments {
    fn load(&self, symbol: &Symbol) -> Result<Option<Sentiment>, PortError> {
        read_json(&self.path(symbol))
    }
    fn save(&self, sentiment: &Sentiment) -> Result<(), PortError> {
        write_json(&self.path(&sentiment.symbol), sentiment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Sample, scratch};
    use signaldesk_application::ports::SampleData;
    use signaldesk_domain::{signal::Action, strategy::Stance};

    fn symbol() -> Symbol {
        Symbol::new("EUR/USD").unwrap()
    }

    #[test]
    fn settings_start_as_the_defaults_and_come_back() {
        let folder = scratch("settings");
        let store = TomlSettings::new(folder.join("settings.toml"));
        assert_eq!(store.load().unwrap(), Settings::default());
        let changed = Settings { history: 700, sample_data: true, ..Settings::default() };
        store.save(&changed).unwrap();
        assert_eq!(store.load().unwrap(), changed);
        fs::write(folder.join("settings.toml"), "history = 1").unwrap();
        assert!(store.load().unwrap_err().0.contains("history"));
        fs::write(folder.join("settings.toml"), "nonsense = 1").unwrap();
        assert!(store.load().is_err());
    }

    #[test]
    fn a_strategy_saved_before_there_was_a_choice_goes_by_new_york() {
        use signaldesk_domain::{rules::presets, session::Session};
        let file = scratch("old-settings").join("settings.toml");
        let store = TomlSettings::new(file.clone());
        let settings = Settings { strategies: presets(), ..Settings::default() };
        store.save(&settings).unwrap();
        assert_eq!(store.load().unwrap(), settings);
        let old: String =
            fs::read_to_string(&file).unwrap().lines().filter(|l| !l.starts_with("session")).map(|l| format!("{l}\n")).collect();
        fs::write(&file, old).unwrap();
        assert!(store.load().unwrap().strategies.iter().all(|s| s.session == Session::NewYork));
    }

    #[test]
    fn shorts_are_kept_and_settings_from_before_the_choice_go_by_the_class() {
        let file = scratch("shorts").join("settings.toml");
        let store = TomlSettings::new(file.clone());
        let mut settings = Settings::default();
        store.save(&settings).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("\nshort ="));
        assert_eq!(store.load().unwrap().instruments.iter().map(|i| i.can_short()).collect::<Vec<_>>(), [false, false, true, true]);
        settings.instruments[0].short = Some(true);
        settings.instruments[2].short = Some(false);
        store.save(&settings).unwrap();
        assert_eq!(store.load().unwrap().instruments.iter().map(|i| i.can_short()).collect::<Vec<_>>(), [true, false, false, true]);
    }

    #[test]
    fn the_calendar_and_readings_come_back() {
        let folder = scratch("news");
        let calendars = JsonCalendar::new(folder.join("calendar.json"));
        let readings = JsonSentiments::new(folder.join("sentiment"));
        assert_eq!(calendars.load().unwrap(), None);
        assert_eq!(readings.load(&symbol()).unwrap(), None);
        let calendar = Calendar { fetched_at: NaiveDateTime::default(), events: vec![] };
        calendars.save(&calendar).unwrap();
        assert_eq!(calendars.load().unwrap(), Some(calendar));
        let reading = Sentiment {
            symbol: symbol(),
            at: NaiveDateTime::default(),
            mood: signaldesk_domain::sentiment::Mood::Bearish,
            confidence: signaldesk_domain::review::Confidence::High,
            summary: "s".into(),
            drivers: vec![],
        };
        readings.save(&reading).unwrap();
        assert_eq!(readings.load(&symbol()).unwrap(), Some(reading));
        fs::write(folder.join("calendar.json"), "{").unwrap();
        assert!(calendars.load().is_err());
    }

    #[test]
    fn candles_come_back_as_they_were() {
        let folder = scratch("candles");
        let store = CsvCandles::new(folder.clone());
        assert!(store.load(&symbol(), Timeframe::M15).unwrap().is_empty());
        let now = chrono::NaiveDate::from_ymd_opt(2026, 6, 1).unwrap().and_hms_opt(9, 0, 0).unwrap();
        let series = Sample.series(&symbol(), Timeframe::M15, 50, now);
        store.save(&symbol(), Timeframe::M15, &series).unwrap();
        assert_eq!(store.load(&symbol(), Timeframe::M15).unwrap(), series);
        fs::write(folder.join("EUR-USD_15min.csv"), "time,open,high,low,close\n2026-01-01T00:00:00,1,0,1,1\n").unwrap();
        assert!(store.load(&symbol(), Timeframe::M15).unwrap_err().0.contains("line 2"));
    }

    #[test]
    fn the_journal_only_grows() {
        let folder = scratch("journal");
        let journal = JsonlJournal::new(folder.join("journal.jsonl"));
        assert!(journal.read().unwrap().is_empty());
        let signal = Signal {
            symbol: symbol(),
            timeframe: Timeframe::D1,
            time: chrono::NaiveDate::from_ymd_opt(2026, 1, 2).unwrap().and_hms_opt(0, 0, 0).unwrap(),
            close: 1.1,
            previous: Stance::Flat,
            stance: Stance::Long,
            action: Action::Buy,
            vetoed: false,
            held_for: None,
            review: None,
        };
        journal.append(&signal).unwrap();
        journal.append(&signal).unwrap();
        assert_eq!(journal.read().unwrap(), [signal.clone(), signal]);
        fs::write(folder.join("journal.jsonl"), "{}\n").unwrap();
        assert!(journal.read().unwrap_err().0.contains("line 1"));
    }

    #[test]
    fn what_cannot_be_read_or_written_says_so() {
        let folder = scratch("broken");
        fs::create_dir_all(folder.join("a-folder")).unwrap();
        assert!(TomlSettings::new(folder.join("a-folder")).load().is_err());
        fs::write(folder.join("a-file"), "").unwrap();
        assert!(TomlSettings::new(folder.join("a-file/settings.toml")).save(&Settings::default()).is_err());
    }

    #[test]
    fn the_rotations_record_is_added_to() {
        let journal = JsonlRotation::new(scratch("rotation").join("rotation.jsonl"));
        assert_eq!(journal.read().unwrap(), []);
        let month = |m| chrono::NaiveDate::from_ymd_opt(2026, m, 1).unwrap();
        let entry = |m| Entry { month: month(m), at: month(m).into(), shares: 3, held: vec![Symbol::new("SPY").unwrap()] };
        journal.append(&entry(1)).unwrap();
        journal.append(&entry(2)).unwrap();
        assert_eq!(journal.read().unwrap(), [entry(1), entry(2)]);
    }
}
