//! What the screens show.

use chrono::NaiveDateTime;
use serde::Serialize;
use signaldesk_domain::{
    backtest::{Report, Stats},
    market::{AssetClass, Candle},
    scorecard::Scorecard,
    signal::{Action, Signal},
    strategy::Line,
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WatchRow {
    pub symbol: String,
    pub class: AssetClass,
    pub price: Option<f64>,
    pub change_pct: Option<f64>,
    /// The latest closes, for the small line.
    pub recent: Vec<f64>,
    pub action: Option<Action>,
    pub vetoed: bool,
}

/// Where the rule changed its mind.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    pub time: NaiveDateTime,
    pub action: Action,
    pub close: f64,
    pub rsi: Option<f64>,
    /// In the direction of the signal, ten candles later, before costs. None while they haven't closed.
    pub after_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChartView {
    pub symbol: String,
    pub timeframe: &'static str,
    pub candles: Vec<Candle>,
    /// The strategy the instrument follows, and what it does in words.
    pub strategy: String,
    pub rule: Vec<String>,
    /// Why the strategy can't decide on this chart, if it can't.
    pub unfit: Option<String>,
    /// What to know about the strategy's figures on these candles.
    pub caveat: Option<&'static str>,
    pub lines: Vec<Line>,
    pub rsi_period: usize,
    pub rsi: Vec<Option<f64>>,
    pub atr: Option<f64>,
    pub marks: Vec<Mark>,
    /// The latest signal: from the journal if it is there, else the rule's alone.
    pub signal: Option<Signal>,
    pub backtest: Stats,
    pub sample: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BacktestView {
    /// The strategy that was tested, and what it does in words.
    pub strategy: String,
    pub rule: Vec<String>,
    /// What to know about its figures on these candles.
    pub caveat: Option<&'static str>,
    #[serde(flatten)]
    pub report: Report,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JournalRow {
    pub signal: Signal,
    pub after_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScorecardView {
    pub card: Scorecard,
    pub conclusive: bool,
    /// Reviewed signals, newest first.
    pub rows: Vec<JournalRow>,
}
