//! Rules and indicators that also run in MetaTrader 5.
//!
//! The files here are the only source. `signaldesk-mql5` translates them to MQL5, so they keep to the subset of Rust
//! it understands: plain functions over `f64`, `i32`, `usize`, `bool` and slices, typed `let`s and `for` loops. No
//! `Option`, no iterators, no closures. The translator refuses anything else.

pub mod indicators;
pub mod ma_crossover;
pub mod rules;
pub mod session;
pub mod vwap_pullback;
