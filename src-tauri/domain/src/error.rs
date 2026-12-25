use crate::code::Fault;
use std::fmt;

/// A rule of the domain that something would break.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    InvalidSymbol(String),
    InvalidCandle(String),
    InvalidStrategy(&'static str),
    /// The strategy is fine, but not for this chart.
    Unfit(&'static str),
    InvalidSettings(String),
    /// A strategy's code doesn't work.
    Code(Fault),
    UnknownInstrument(String),
    InvalidDrawing(String),
    NotEnoughCandles {
        needed: usize,
        have: usize,
    },
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSymbol(s) => write!(f, "not a symbol: {s:?}"),
            Self::InvalidCandle(why) => write!(f, "bad candle: {why}"),
            Self::InvalidStrategy(why) => write!(f, "bad strategy: {why}"),
            Self::Unfit(why) => f.write_str(why),
            Self::Code(fault) => write!(f, "{fault}"),
            Self::InvalidSettings(why) => write!(f, "bad settings: {why}"),
            Self::UnknownInstrument(s) => write!(f, "{s} is not on the watchlist"),
            Self::InvalidDrawing(why) => write!(f, "drawing left out: {why}"),
            Self::NotEnoughCandles { needed, have } => write!(f, "needs {needed} candles, has {have}"),
        }
    }
}

impl std::error::Error for DomainError {}
