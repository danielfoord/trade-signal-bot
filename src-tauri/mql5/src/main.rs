//! `generate` writes the MQL5; `check <file>` compares MetaTrader's results with the app's.

use std::{fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["generate"] => {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mql5/Include/SignalDesk.mqh");
            let text = signaldesk_mql5::include_file().map_err(|e| e.to_string())?;
            fs::write(&path, text).map_err(|e| e.to_string())?;
            Ok("wrote mql5/Include/SignalDesk.mqh".into())
        }
        ["check", file, rest @ ..] => {
            let csv = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let (bars, differ) = signaldesk_mql5::parity::check(&csv, rest != ["--long-only"])?;
            if differ.is_empty() {
                Ok(format!("{bars} bars, all the same"))
            } else {
                Err(format!("{} of {bars} bars differ, first at {}", differ.len(), differ[0]))
            }
        }
        _ => Err("usage: signaldesk-mql5 generate | check <parity.csv> [--long-only]".into()),
    }
}
