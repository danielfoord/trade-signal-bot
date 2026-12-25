//! The words and rules of Signal Desk, as `docs/domain-model.md` has them.
//!
//! Nothing here reads a file, opens a connection, looks at the clock or knows of a window. Whoever uses it brings the
//! candles and the time. The test `the_domain_stands_alone` sees to that.

pub mod backtest;
pub mod calendar;
pub mod drawing;
pub mod error;
pub mod indicators;
pub mod market;
pub mod review;
pub mod schedule;
pub mod scorecard;
pub mod sentiment;
pub mod settings;
pub mod signal;
pub mod strategy;

pub use error::DomainError;
