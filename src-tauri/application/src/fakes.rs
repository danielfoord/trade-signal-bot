//! Stand-ins for everything outside, all in memory.

use crate::{ChatTurn, Desk, PortError, ports::*};
use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use signaldesk_domain::{
    calendar::{Calendar, Event, Impact},
    code::{Fault, Run},
    market::{Candle, Instrument, Series, Symbol, Timeframe},
    review::{Confidence, Review, Verdict},
    rotation::Entry,
    rules::{Comparison, Condition, Operand, Rules},
    sentiment::{Mood, Sentiment},
    session::Session,
    settings::Settings,
    signal::Signal,
    strategy::{Stance, Strategy},
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

struct State {
    settings: Settings,
    candles: HashMap<(Symbol, Timeframe), Series>,
    journal: Vec<Signal>,
    secrets: HashMap<Secret, String>,
    signed_in: bool,
    sent: Vec<String>,
    questions: Vec<String>,
    history_length: usize,
    reviews: usize,
    verdict: Verdict,
    drawings: Vec<DrawingRequest>,
    draft: Rules,
    /// What Claude was last asked to change.
    changed: Option<Rules>,
    rotation_candles: HashMap<Symbol, Series>,
    rotation: Vec<Entry>,
    /// Downloads that are let through before the plan's limit is reached.
    downloads: usize,
    later: TimeDelta,
    fail_fetch: Option<String>,
    fail_webhook: bool,
    events: Vec<Event>,
    calendar: Option<Calendar>,
    calendar_fetches: usize,
    fail_calendar: bool,
    sentiments: HashMap<Symbol, Sentiment>,
    readings: usize,
    fail_sentiment: bool,
    reviewed_with_news: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            candles: HashMap::new(),
            journal: Vec::new(),
            secrets: HashMap::new(),
            signed_in: false,
            sent: Vec::new(),
            questions: Vec::new(),
            history_length: 0,
            reviews: 0,
            verdict: Verdict::Agree,
            drawings: Vec::new(),
            draft: Rules::default(),
            changed: None,
            rotation_candles: HashMap::new(),
            rotation: Vec::new(),
            downloads: usize::MAX,
            later: TimeDelta::zero(),
            fail_fetch: None,
            fail_webhook: false,
            events: Vec::new(),
            calendar: None,
            calendar_fetches: 0,
            fail_calendar: false,
            sentiments: HashMap::new(),
            readings: 0,
            fail_sentiment: false,
            reviewed_with_news: false,
        }
    }
}

#[derive(Clone, Default)]
pub struct World(Arc<Mutex<State>>);

fn start() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2020, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap()
}

fn candles(closes: impl Iterator<Item = f64>) -> Series {
    let mut open = None;
    Series::new(
        closes
            .enumerate()
            .map(|(i, close)| {
                let o = open.unwrap_or(close);
                open = Some(close);
                Candle::new(start() + TimeDelta::days(i as i64), o, o.max(close) + 1.0, o.min(close) - 1.0, close).unwrap()
            })
            .collect(),
    )
}

/// Falls, then turns: the rule buys on the last candle.
fn turning() -> Series {
    let strategy = Strategy { rsi_max_long: 100.0, ..Strategy::default() };
    for up in 1..80 {
        let series = candles((0..120).map(|i| 200.0 - i as f64 * 0.5).chain((1..=up).map(|i| 140.0 + i as f64)));
        let stances = strategy.stances(&series, false);
        if stances[stances.len() - 1] != stances[stances.len() - 2] {
            return series;
        }
    }
    panic!("it never turned")
}

impl World {
    /// AAPL alone has candles, and the rule wants to buy it.
    pub fn buying() -> Self {
        let world = Self::default();
        {
            let mut state = world.0.lock().unwrap();
            state.settings.strategy.rsi_max_long = 100.0;
            state.candles.insert((Symbol::new("AAPL").unwrap(), Timeframe::D1), turning());
        }
        world
    }

    pub fn sample() -> Self {
        let world = Self::default();
        world.0.lock().unwrap().settings.sample_data = true;
        world
    }

    pub fn secret(&self, secret: Secret) -> Option<String> {
        self.0.lock().unwrap().secrets.get(&secret).cloned()
    }
    pub fn journal(&self) -> Vec<Signal> {
        self.0.lock().unwrap().journal.clone()
    }
    pub fn sent(&self) -> Vec<String> {
        self.0.lock().unwrap().sent.clone()
    }
    pub fn questions(&self) -> Vec<String> {
        self.0.lock().unwrap().questions.clone()
    }
    pub fn history_length(&self) -> usize {
        self.0.lock().unwrap().history_length
    }
    pub fn reviews(&self) -> usize {
        self.0.lock().unwrap().reviews
    }
    pub fn stored(&self) -> usize {
        self.0.lock().unwrap().candles.len()
    }
    pub fn set_verdict(&self, verdict: Verdict) {
        self.0.lock().unwrap().verdict = verdict;
    }
    pub fn will_draw(&self, drawings: Vec<DrawingRequest>) {
        self.0.lock().unwrap().drawings = drawings;
    }
    pub fn will_draft(&self, rules: Rules) {
        self.0.lock().unwrap().draft = rules;
    }
    pub fn changed(&self) -> Option<Rules> {
        self.0.lock().unwrap().changed.clone()
    }
    /// As if the file had been edited by hand.
    pub fn put_settings(&self, settings: Settings) {
        self.0.lock().unwrap().settings = settings;
    }
    /// Lets so many more downloads through.
    pub fn allow_downloads(&self, count: usize) {
        self.0.lock().unwrap().downloads = count;
    }
    pub fn wait(&self, days: i64) {
        self.0.lock().unwrap().later += TimeDelta::days(days);
    }
    pub fn rotation_record(&self) -> Vec<Entry> {
        self.0.lock().unwrap().rotation.clone()
    }
    pub fn fail_fetch(&self, symbol: &str) {
        self.0.lock().unwrap().fail_fetch = Some(symbol.into());
    }
    /// A dollar event so many minutes from now. Forgets the stored calendar so that it is seen.
    pub fn add_event(&self, impact: Impact, minutes: i64) {
        let mut state = self.0.lock().unwrap();
        state.events.push(Event {
            title: "CPI".into(),
            currency: "USD".into(),
            impact,
            time: start() + TimeDelta::days(5000) + TimeDelta::minutes(minutes),
        });
        state.calendar = None;
    }
    pub fn clear_events(&self) {
        let mut state = self.0.lock().unwrap();
        state.events.clear();
        state.calendar = None;
    }
    pub fn calendar_fetches(&self) -> usize {
        self.0.lock().unwrap().calendar_fetches
    }
    pub fn fail_calendar(&self) {
        self.0.lock().unwrap().fail_calendar = true;
    }
    pub fn readings(&self) -> usize {
        self.0.lock().unwrap().readings
    }
    pub fn fail_sentiment(&self) {
        self.0.lock().unwrap().fail_sentiment = true;
    }
    pub fn reviewed_with_news(&self) -> bool {
        self.0.lock().unwrap().reviewed_with_news
    }
    pub fn fail_webhook(&self) {
        self.0.lock().unwrap().fail_webhook = true;
    }
}

impl SettingsStore for World {
    fn load(&self) -> Result<Settings, PortError> {
        Ok(self.0.lock().unwrap().settings.clone())
    }
    fn save(&self, settings: &Settings) -> Result<(), PortError> {
        self.0.lock().unwrap().settings = settings.clone();
        Ok(())
    }
}

impl CandleStore for World {
    fn load(&self, symbol: &Symbol, timeframe: Timeframe) -> Result<Series, PortError> {
        Ok(self.0.lock().unwrap().candles.get(&(symbol.clone(), timeframe)).cloned().unwrap_or_default())
    }
    fn save(&self, symbol: &Symbol, timeframe: Timeframe, series: &Series) -> Result<(), PortError> {
        self.0.lock().unwrap().candles.insert((symbol.clone(), timeframe), series.clone());
        Ok(())
    }
}

impl Journal for World {
    fn read(&self) -> Result<Vec<Signal>, PortError> {
        Ok(self.journal())
    }
    fn append(&self, signal: &Signal) -> Result<(), PortError> {
        self.0.lock().unwrap().journal.push(signal.clone());
        Ok(())
    }
}

impl Secrets for World {
    fn get(&self, secret: Secret) -> Result<Option<String>, PortError> {
        Ok(self.secret(secret))
    }
    fn set(&self, secret: Secret, value: Option<&str>) -> Result<(), PortError> {
        let secrets = &mut self.0.lock().unwrap().secrets;
        match value {
            Some(v) => secrets.insert(secret, v.into()),
            None => secrets.remove(&secret),
        };
        Ok(())
    }
}

impl Account for World {
    fn credential(&self) -> Result<Option<Credential>, PortError> {
        Ok(self.0.lock().unwrap().signed_in.then(|| Credential::SignIn("token".into())))
    }
    fn sign_in(&self, _: &mut dyn FnMut(SignInStep)) -> Result<(), PortError> {
        self.0.lock().unwrap().signed_in = true;
        Ok(())
    }
    fn sign_out(&self) -> Result<(), PortError> {
        self.0.lock().unwrap().signed_in = false;
        Ok(())
    }
}

impl MarketData for World {
    fn fetch(&self, _: &str, instrument: &Instrument, _: Timeframe, count: usize) -> Result<Vec<Candle>, PortError> {
        if self.0.lock().unwrap().fail_fetch.as_deref() == Some(instrument.symbol.as_str()) {
            return Err(PortError("no such symbol".into()));
        }
        {
            let mut state = self.0.lock().unwrap();
            state.downloads = state.downloads.checked_sub(1).ok_or(PortError("out of credits".into()))?;
        }
        if count == 5000 {
            return Ok(fund(&instrument.symbol, self.now()));
        }
        Ok(turning().candles().to_vec())
    }
}

/// Buys above the average and leaves at a loss of 3%.
pub fn buy_and_stop() -> Rules {
    let above = Condition { left: Operand::Close, is: Comparison::Above, right: Operand::Sma { period: 10 } };
    Rules { name: "Buy and stop".into(), stop_pct: 3.0, open_long: vec![above], ..Rules::default() }
}

/// Code that says "wrong" doesn't work. Any other is long throughout.
impl Scripts for World {
    fn check(&self, code: &str) -> Result<(), Fault> {
        if code.contains("wrong") { Err(Fault { line: 2, column: 1, message: "that is wrong".into() }) } else { Ok(()) }
    }
    fn run(&self, code: &str, series: &Series, _: Timeframe, _: Session, _: bool) -> Result<Run, Fault> {
        self.check(code)?;
        Ok(Run { stances: vec![Stance::Long; series.len()], warm_up: 1, ..Run::default() })
    }
}

pub fn coded(code: &str) -> Rules {
    Rules { name: "Coded".into(), code: Some(code.into()), ..Rules::default() }
}

impl Exporter for World {
    fn mql5(&self, rules: &Rules) -> Result<PathBuf, PortError> {
        Ok(PathBuf::from(format!("{}.mq5", rules.name)))
    }
}

impl Claude for World {
    fn draft(
        &self,
        _: &Credential,
        _: &str,
        wish: &str,
        current: Option<&Rules>,
        wrong: Option<(&Rules, &str)>,
    ) -> Result<Draft, PortError> {
        let mut state = self.0.lock().unwrap();
        state.questions.push(wrong.map_or(wish, |(_, why)| why).into());
        state.changed = current.cloned();
        Ok(Draft { rules: state.draft.clone(), notes: "n".into() })
    }
    fn sentiment(&self, _: &Credential, _: &str, instrument: &Instrument, now: NaiveDateTime) -> Result<Sentiment, PortError> {
        let mut state = self.0.lock().unwrap();
        if state.fail_sentiment {
            return Err(PortError("the search failed".into()));
        }
        state.readings += 1;
        let symbol = instrument.symbol.clone();
        Ok(Sentiment { symbol, at: now, mood: Mood::Neutral, confidence: Confidence::Low, summary: "s".into(), drivers: vec![] })
    }
    fn review(&self, _: &Credential, _: &str, snapshot: &Snapshot) -> Result<Review, PortError> {
        let mut state = self.0.lock().unwrap();
        state.reviewed_with_news = snapshot.news.is_some();
        state.reviews += 1;
        Ok(Review {
            verdict: state.verdict,
            confidence: Confidence::Medium,
            rationale: "r".into(),
            invalidation: "i".into(),
            risks: vec![],
        })
    }
    fn ask(
        &self,
        _: &Credential,
        _: &str,
        _: &Snapshot,
        history: &[ChatTurn],
        question: &str,
        on_reply: &mut dyn FnMut(&str),
    ) -> Result<Answer, PortError> {
        on_reply("He");
        on_reply("Here.");
        let mut state = self.0.lock().unwrap();
        state.questions.push(question.into());
        state.history_length = history.len();
        Ok(Answer { reply: "Here.".into(), drawings: state.drawings.clone() })
    }
}

impl Webhook for World {
    fn send(&self, _: &str, message: &str) -> Result<(), PortError> {
        let mut state = self.0.lock().unwrap();
        if state.fail_webhook {
            return Err(PortError("the webhook answered 500".into()));
        }
        state.sent.push(message.into());
        Ok(())
    }
}

impl SampleData for World {
    fn series(&self, _: &Symbol, _: Timeframe, count: usize, _: NaiveDateTime) -> Series {
        candles((0..count).map(|i| 100.0 + 20.0 * (i as f64 / 40.0).sin() + (i as f64 / 5.0).sin()))
    }
}

impl SentimentStore for World {
    fn load(&self, symbol: &Symbol) -> Result<Option<Sentiment>, PortError> {
        Ok(self.0.lock().unwrap().sentiments.get(symbol).cloned())
    }
    fn save(&self, sentiment: &Sentiment) -> Result<(), PortError> {
        self.0.lock().unwrap().sentiments.insert(sentiment.symbol.clone(), sentiment.clone());
        Ok(())
    }
}

impl CalendarFeed for World {
    fn fetch(&self) -> Result<Vec<Event>, PortError> {
        let mut state = self.0.lock().unwrap();
        if state.fail_calendar {
            return Err(PortError("the calendar is down".into()));
        }
        state.calendar_fetches += 1;
        Ok(state.events.clone())
    }
}

impl CalendarStore for World {
    fn load(&self) -> Result<Option<Calendar>, PortError> {
        Ok(self.0.lock().unwrap().calendar.clone())
    }
    fn save(&self, calendar: &Calendar) -> Result<(), PortError> {
        self.0.lock().unwrap().calendar = Some(calendar.clone());
        Ok(())
    }
}

impl Clock for World {
    fn now(&self) -> NaiveDateTime {
        start() + TimeDelta::days(5000) + self.0.lock().unwrap().later
    }
}

/// The rotation's candles are kept apart from the watchlist's.
struct Funds(World);

impl CandleStore for Funds {
    fn load(&self, symbol: &Symbol, _: Timeframe) -> Result<Series, PortError> {
        Ok(self.0.0.lock().unwrap().rotation_candles.get(symbol).cloned().unwrap_or_default())
    }
    fn save(&self, symbol: &Symbol, _: Timeframe, series: &Series) -> Result<(), PortError> {
        self.0.0.lock().unwrap().rotation_candles.insert(symbol.clone(), series.clone());
        Ok(())
    }
}

impl RotationJournal for World {
    fn read(&self) -> Result<Vec<Entry>, PortError> {
        Ok(self.0.lock().unwrap().rotation.clone())
    }
    fn append(&self, entry: &Entry) -> Result<(), PortError> {
        self.0.lock().unwrap().rotation.push(entry.clone());
        Ok(())
    }
}

/// Five years up to yesterday. SPY, QQQ and GLD rise, GLD the most; the rest fall.
fn fund(symbol: &Symbol, now: NaiveDateTime) -> Vec<Candle> {
    let daily: f64 = match symbol.as_str() {
        "GLD" => 1.0008,
        "QQQ" => 1.0006,
        "SPY" => 1.0004,
        _ => 0.9998,
    };
    (0..1800)
        .map(|i| {
            let (open, close) = (100.0 * daily.powi(i), 100.0 * daily.powi(i + 1));
            Candle::new(now - TimeDelta::days(i64::from(1800 - i)), open, open.max(close), open.min(close), close).unwrap()
        })
        .collect()
}

pub fn desk(world: World) -> (Desk, World) {
    let desk = Desk {
        settings: Box::new(world.clone()),
        candles: Box::new(world.clone()),
        journal: Box::new(world.clone()),
        secrets: Box::new(world.clone()),
        account: Box::new(world.clone()),
        market: Box::new(world.clone()),
        claude: Box::new(world.clone()),
        webhook: Box::new(world.clone()),
        sample: Box::new(world.clone()),
        clock: Box::new(world.clone()),
        sentiments: Box::new(world.clone()),
        calendar_feed: Box::new(world.clone()),
        calendar_store: Box::new(world.clone()),
        exporter: Box::new(world.clone()),
        scripts: Box::new(world.clone()),
        rotation_candles: Box::new(Funds(world.clone())),
        rotation_journal: Box::new(world.clone()),
    };
    (desk, world)
}
