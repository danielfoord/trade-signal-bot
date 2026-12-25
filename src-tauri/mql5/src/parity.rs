//! Compares what MetaTrader worked out with what the app works out from the same closes.

use chrono::{DateTime, TimeDelta};
use signaldesk_domain::{
    market::{Candle, Series},
    strategy::Strategy,
};

/// Reads `time,close,stance` lines, as `SignalDeskParity.mq5` writes them with the default settings, and returns how
/// many bars there were and the times of those that differ.
pub fn check(csv: &str, can_short: bool) -> Result<(usize, Vec<String>), String> {
    let mut candles = Vec::new();
    let mut theirs = Vec::new();
    for (i, line) in csv.lines().enumerate().skip(1) {
        let bad = || format!("line {}: expected time,close,stance", i + 1);
        let mut fields = line.trim().split(',');
        let (Some(time), Some(close), Some(stance)) = (fields.next(), fields.next(), fields.next()) else {
            return Err(bad());
        };
        let close: f64 = close.parse().map_err(|_| bad())?;
        let stance: f64 = stance.parse().map_err(|_| bad())?;
        // Only the closes and their order matter to the rule, so the times here are made up.
        let at = DateTime::UNIX_EPOCH.naive_utc() + TimeDelta::days(candles.len() as i64);
        candles.push(Candle::new(at, close, close, close, close).map_err(|e| e.to_string())?);
        theirs.push((time.to_string(), stance));
    }
    if candles.is_empty() {
        return Err("no bars".into());
    }
    let ours = Strategy::default().stances(&Series::new(candles), can_short);
    let differ = theirs.iter().zip(ours).filter(|((_, a), b)| *a != b.sign()).map(|((time, _), _)| time.clone());
    Ok((theirs.len(), differ.collect()))
}
