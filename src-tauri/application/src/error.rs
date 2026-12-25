use crate::ports::Secret;
use signaldesk_domain::DomainError;
use std::fmt;

/// An adapter couldn't do its job. The message is shown to the user, so it must never hold a key or a secret address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortError(pub String);

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PortError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Domain(DomainError),
    Port(PortError),
    MissingSecret(Secret),
    NoData(String),
    SignedOut,
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(e) => e.fmt(f),
            Self::Port(e) => e.fmt(f),
            Self::MissingSecret(s) => write!(f, "no {}: add it in Settings", s.title()),
            Self::SignedOut => f.write_str("not signed in to Claude: sign in from Settings"),
            Self::NoData(symbol) => {
                write!(f, "no candles for {symbol} yet: Fetch and analyse gets them, for the timeframe chosen in Settings")
            }
        }
    }
}

impl std::error::Error for AppError {}

impl From<DomainError> for AppError {
    fn from(e: DomainError) -> Self {
        Self::Domain(e)
    }
}

impl From<PortError> for AppError {
    fn from(e: PortError) -> Self {
        Self::Port(e)
    }
}
