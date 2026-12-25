//! The words and rules of SignalDesk, as `docs/domain-model.md` has them.
//!
//! Nothing here reads a file, opens a connection, looks at the clock or knows of a window. Whoever uses it brings the
//! candles and the time. The test `the_domain_stands_alone` sees to that.

pub mod backtest;
pub mod calendar;
pub mod code;
pub mod drawing;
pub mod error;
pub mod indicators;
pub mod market;
// Written for the MQL5 translator, which has no iterators to offer in place of an index.
#[allow(clippy::needless_range_loop, clippy::too_many_arguments, clippy::manual_range_contains)]
pub mod portable;
pub mod review;
pub mod rotation;
pub mod rules;
pub mod schedule;
pub mod scorecard;
pub mod sentiment;
pub mod session;
pub mod settings;
pub mod signal;
pub mod strategy;

pub use error::DomainError;
