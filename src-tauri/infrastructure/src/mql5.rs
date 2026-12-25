//! A strategy as an MQL5 indicator: arrows and alerts on a MetaTrader 5 chart. It places no trades.
//!
//! The rules themselves run in the code that is translated from `domain/src/portable`, so MetaTrader decides as the
//! backtest did.

use signaldesk_application::{PortError, ports::Exporter};
use signaldesk_domain::{rules::Rules, session::Session};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::PathBuf,
};

const LIBRARY: &str = include_str!("../../../mql5/Include/SignalDesk.mqh");
const INDICATOR: &str = include_str!("strategy.mq5");
/// What fills in the positions, for each kind of strategy.
const CONDITIONS: &str = include_str!("conditions.mq5");
const PULLBACK: &str = include_str!("pullback.mq5");

fn list<T>(values: &[T], word: impl Fn(&T) -> String) -> String {
    values.iter().map(word).collect::<Vec<_>>().join(", ")
}

/// The whole file, which needs nothing beside it.
pub fn indicator(rules: &Rules) -> String {
    let t = rules.table();
    let (whole, number) = (|n: &i32| n.to_string(), |n: &f64| format!("{n:?}"));
    let period = |n: &usize| n.to_string();
    let about = [rules.name.clone()].into_iter().chain(rules.sentences()).map(|line| format!("// {line}\n")).collect::<String>();
    // The words come last, so that nothing in a name is taken for a place to fill in.
    let pullback = rules.pullback.unwrap_or_default();
    let decide = if rules.pullback.is_some() { PULLBACK } else { CONDITIONS };
    [
        ("{DECIDE}", decide.replace("\r\n", "\n")),
        ("{SIDES}", (pullback.sides as i32).to_string()),
        ("{BIAS}", (pullback.bias as i32).to_string()),
        ("{TARGET_R}", number(&pullback.target_r)),
        ("{PARTS}", list(&t.parts, whole)),
        ("{LEFT_KINDS}", list(&t.left_kinds, whole)),
        ("{LEFT_PERIODS}", list(&t.left_periods, period)),
        ("{LEFT_NUMBERS}", list(&t.left_numbers, number)),
        ("{COMPARISONS}", list(&t.comparisons, whole)),
        ("{RIGHT_KINDS}", list(&t.right_kinds, whole)),
        ("{RIGHT_PERIODS}", list(&t.right_periods, period)),
        ("{RIGHT_NUMBERS}", list(&t.right_numbers, number)),
        ("{STOP}", number(&rules.stop_pct)),
        ("{TARGET}", number(&rules.target_pct)),
        ("{DAY_TRADE}", rules.day_trade.to_string()),
        ("{LONDON}", (rules.session == Session::London).to_string()),
        ("{WARM_UP}", rules.warm_up().to_string()),
        ("{LIBRARY}", LIBRARY.replace("\r\n", "\n").replace("#property strict\n", "")),
        ("{ABOUT}", about),
    ]
    .into_iter()
    .fold(INDICATOR.replace("\r\n", "\n"), |text, (place, value)| text.replace(place, &value))
}

pub struct Mql5 {
    folder: PathBuf,
}

impl Mql5 {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }
}

impl Exporter for Mql5 {
    /// Never writes over a file that is there: the user may have changed it.
    fn mql5(&self, rules: &Rules) -> Result<PathBuf, PortError> {
        let name: String = rules.name.trim().chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
        let failed = |e: std::io::Error| PortError(format!("can't write to {}: {e}", self.folder.display()));
        fs::create_dir_all(&self.folder).map_err(failed)?;
        for n in 1..1000 {
            let path = self.folder.join(if n == 1 { format!("{name}.mq5") } else { format!("{name}_{n}.mq5") });
            match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    file.write_all(indicator(rules).as_bytes()).map_err(failed)?;
                    return Ok(path);
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(failed(e)),
            }
        }
        Err(PortError(format!("{} is full of exports of {}", self.folder.display(), rules.name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch;

    #[test]
    fn an_export_is_whole_and_never_replaces_another() {
        let rules = Rules { name: "../Dips {STOP}".into(), stop_pct: 2.5, ..Rules::default() };
        let folder = scratch("mql5");
        let exporter = Mql5::new(folder.clone());
        let (first, second) = (exporter.mql5(&rules).unwrap(), exporter.mql5(&rules).unwrap());
        assert_eq!((first, second), (folder.join("___Dips__STOP_.mq5"), folder.join("___Dips__STOP__2.mq5")));
        let text = fs::read_to_string(folder.join("___Dips__STOP_.mq5")).unwrap();
        assert!(text.contains("sd_rules(") && text.contains("2.5") && text.contains("// ../Dips {STOP}\n"));
        assert!(!text.contains("{LIBRARY}") && !text.contains("OrderSend"));
    }
}
