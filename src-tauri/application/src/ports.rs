//! What the use cases need from outside. `infrastructure` brings the real ones, the tests bring fakes.

use crate::{ChatTurn, PortError};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use signaldesk_domain::{
    backtest::Stats,
    calendar::{Calendar, Event},
    code::{Fault, Run},
    drawing::Shape,
    market::{Candle, Instrument, Series, Symbol, Timeframe},
    review::Review,
    rotation::Entry,
    rules::Rules,
    sentiment::Sentiment,
    session::Session,
    settings::Settings,
    signal::Signal,
    strategy::Stance,
};
use std::path::PathBuf;

/// The things that are never written to the settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Secret {
    TwelveDataKey,
    WebhookUrl,
}

impl Secret {
    pub const ALL: [Self; 2] = [Self::TwelveDataKey, Self::WebhookUrl];

    pub fn title(self) -> &'static str {
        match self {
            Self::TwelveDataKey => "Twelve Data API key",
            Self::WebhookUrl => "webhook address",
        }
    }
}

pub trait SettingsStore: Send + Sync {
    /// The defaults if nothing was saved yet.
    fn load(&self) -> Result<Settings, PortError>;
    fn save(&self, settings: &Settings) -> Result<(), PortError>;
}

pub trait CandleStore: Send + Sync {
    /// Empty if there are none.
    fn load(&self, symbol: &Symbol, timeframe: Timeframe) -> Result<Series, PortError>;
    fn save(&self, symbol: &Symbol, timeframe: Timeframe, series: &Series) -> Result<(), PortError>;
}

pub trait Journal: Send + Sync {
    fn read(&self) -> Result<Vec<Signal>, PortError>;
    fn append(&self, signal: &Signal) -> Result<(), PortError>;
}

/// The record of the monthly rotation, oldest first. It is only added to.
pub trait RotationJournal: Send + Sync {
    fn read(&self) -> Result<Vec<Entry>, PortError>;
    fn append(&self, entry: &Entry) -> Result<(), PortError>;
}

pub trait Secrets: Send + Sync {
    fn get(&self, secret: Secret) -> Result<Option<String>, PortError>;
    /// None forgets it.
    fn set(&self, secret: Secret, value: Option<&str>) -> Result<(), PortError>;
}

/// What a request to Claude is signed with.
#[derive(Clone, PartialEq, Eq)]
pub enum Credential {
    /// From the environment, for CI and servers.
    ApiKey(String),
    /// The short-lived token of the user's own sign-in.
    SignIn(String),
}

/// How far a sign-in is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInStep {
    /// Fetching the sign-in tool, which only happens the first time. In percent, if the size is known.
    Downloading(Option<u64>),
    /// Waiting for the user to finish in the browser.
    InBrowser,
}

/// The user's Claude account.
pub trait Account: Send + Sync {
    /// None if not signed in.
    fn credential(&self) -> Result<Option<Credential>, PortError>;
    /// Opens the browser and waits for the user to finish there.
    fn sign_in(&self, on_step: &mut dyn FnMut(SignInStep)) -> Result<(), PortError>;
    fn sign_out(&self) -> Result<(), PortError>;
}

pub trait MarketData: Send + Sync {
    fn fetch(&self, key: &str, instrument: &Instrument, timeframe: Timeframe, count: usize) -> Result<Vec<Candle>, PortError>;
}

/// Everything Claude sees about a signal. All the numbers are worked out here, none by Claude.
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub symbol: String,
    pub timeframe: &'static str,
    pub as_of: NaiveDateTime,
    pub rule_previous: Stance,
    pub rule_target: Stance,
    pub close: f64,
    /// What the rule does, in words.
    pub rule: Vec<String>,
    /// The latest value of each average, high or low that the rule uses.
    pub indicators: Vec<(String, Option<f64>)>,
    pub rsi: Option<f64>,
    pub atr_14: Option<f64>,
    pub last_candles: Vec<Candle>,
    pub backtest_recent: Stats,
    /// How the news leans, if it was read.
    pub news: Option<Sentiment>,
    /// Scheduled news under way right now, during which nothing new should be opened.
    pub blackout: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawingRequest {
    pub label: String,
    pub shape: Shape,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub reply: String,
    pub drawings: Vec<DrawingRequest>,
}

pub trait Claude: Send + Sync {
    fn review(&self, credential: &Credential, model: &str, snapshot: &Snapshot) -> Result<Review, PortError>;
    /// Searches public and trading news and says how it leans. Links must be ones the search returned.
    fn sentiment(&self, credential: &Credential, model: &str, instrument: &Instrument, now: NaiveDateTime) -> Result<Sentiment, PortError>;
    /// A question about the chart. `history` is what was said before, oldest first. `on_reply` gets the reply so far
    /// each time there is more of it.
    fn ask(
        &self,
        credential: &Credential,
        model: &str,
        chart: &Snapshot,
        history: &[ChatTurn],
        question: &str,
        on_reply: &mut dyn FnMut(&str),
    ) -> Result<Answer, PortError>;
    /// Turns a description into conditions, or into code where they can't say it. `current` is the strategy to change, if it
    /// isn't a new one. `wrong` is an earlier try and what was wrong with it. The rules may not be valid.
    fn draft(
        &self,
        credential: &Credential,
        model: &str,
        wish: &str,
        current: Option<&Rules>,
        wrong: Option<(&Rules, &str)>,
    ) -> Result<Draft, PortError>;
}

/// A strategy drafted from the user's words.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Draft {
    pub rules: Rules,
    /// What was chosen for the user, or can't be said in rules.
    pub notes: String,
}

/// Runs strategies that are written in code. The code sees candles that have closed and nothing else.
pub trait Scripts: Send + Sync {
    /// Whether it can be read at all.
    fn check(&self, code: &str) -> Result<(), Fault>;
    /// What it decides at each close.
    fn run(&self, code: &str, series: &Series, timeframe: Timeframe, session: Session, can_short: bool) -> Result<Run, Fault>;
}

/// Writes strategies in the language of another program.
pub trait Exporter: Send + Sync {
    /// An MQL5 indicator for MetaTrader 5. Gives the file it wrote.
    fn mql5(&self, rules: &Rules) -> Result<PathBuf, PortError>;
}

pub trait Webhook: Send + Sync {
    fn send(&self, url: &str, message: &str) -> Result<(), PortError>;
}

pub trait SampleData: Send + Sync {
    /// Made-up candles that end at `now`. Not market data.
    fn series(&self, symbol: &Symbol, timeframe: Timeframe, count: usize, now: NaiveDateTime) -> Series;
}

pub trait Clock: Send + Sync {
    fn now(&self) -> NaiveDateTime;
}

pub trait SentimentStore: Send + Sync {
    /// The last reading for a symbol.
    fn load(&self, symbol: &Symbol) -> Result<Option<Sentiment>, PortError>;
    fn save(&self, sentiment: &Sentiment) -> Result<(), PortError>;
}

pub trait CalendarFeed: Send + Sync {
    /// This week's scheduled events.
    fn fetch(&self) -> Result<Vec<Event>, PortError>;
}

pub trait CalendarStore: Send + Sync {
    fn load(&self) -> Result<Option<Calendar>, PortError>;
    fn save(&self, calendar: &Calendar) -> Result<(), PortError>;
}
