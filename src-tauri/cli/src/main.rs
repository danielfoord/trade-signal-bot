//! The same use cases as the window, from a terminal. Alerts only.

use clap::{Parser, Subcommand};
use signaldesk_application::{AppError, Desk, Tested, describe, describe_rotation, ports::SignInStep};
use signaldesk_domain::{market::Symbol, rotation::Entry};
use std::{path::PathBuf, process::ExitCode};

#[derive(Parser)]
struct Cli {
    /// Where settings, candles and the journal are kept.
    #[arg(long, default_value = "signal-desk-data")]
    folder: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sign in to Claude in the browser.
    Login,
    /// Download candles (needs TWELVEDATA_API_KEY).
    Fetch,
    /// Signals for the latest closed candle (needs a sign-in unless --no-claude).
    Signal {
        #[arg(long)]
        no_claude: bool,
    },
    /// What recent news says about an instrument (needs a sign-in).
    News { symbol: String },
    /// Backtest every instrument with the strategy it follows.
    Backtest,
    /// What the monthly rotation holds, and what it did. Downloads what is missing (needs TWELVEDATA_API_KEY).
    Rotation {
        /// Use the candles that are there.
        #[arg(long)]
        offline: bool,
    },
    /// Compare signals Claude agreed with and those it didn't.
    Score {
        #[arg(long, default_value_t = 10)]
        horizon: usize,
    },
}

/// Prints what went wrong for single instruments; any of it makes the run fail.
fn report(problems: &[(String, AppError)]) -> ExitCode {
    for (symbol, e) in problems {
        eprintln!("{symbol}: {e}");
    }
    if problems.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn run(desk: &Desk, command: Command) -> Result<ExitCode, AppError> {
    match command {
        Command::Login => {
            let mut said = false;
            desk.sign_in(&mut |step| match step {
                SignInStep::Downloading(_) if said => {}
                SignInStep::Downloading(_) => {
                    said = true;
                    eprintln!("Downloading Anthropic's sign-in tool…");
                }
                SignInStep::InBrowser => eprintln!("Finish in your browser…"),
            })?;
            println!("Signed in.");
            Ok(ExitCode::SUCCESS)
        }
        Command::Fetch => Ok(report(&desk.refresh(desk.settings()?.timeframe)?)),
        Command::Signal { no_claude } => {
            let done = desk.analyse(desk.settings()?.timeframe, !no_claude)?;
            for outcome in &done.outcomes {
                let known = if outcome.known { " (already journalled)" } else { "" };
                let waiting = match outcome.waiting.as_ref().and_then(|w| w.until) {
                    Some(until) => format!(" (look again after {until} UTC)"),
                    None => String::new(),
                };
                println!("{}{known}{waiting}\n", describe(&outcome.signal));
            }
            Ok(report(&done.problems))
        }
        Command::News { symbol } => {
            let symbol = Symbol::new(symbol)?;
            let agenda = desk.agenda(&symbol)?;
            if let Some(blackout) = agenda.blackout {
                println!("No new positions now: {}", blackout.reason);
            }
            let read = desk.sentiment(&symbol, false)?;
            println!("{symbol}: {:?}, {:?} confidence\n{}", read.mood, read.confidence, read.summary);
            for d in read.drivers {
                println!("- {:?}: {} <{}>", d.leaning, d.headline, d.url);
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Backtest => {
            let settings = desk.settings()?;
            println!(
                "{:<9} {:>6} {:>9} {:>9} {:>8} {:>7} {:>7} {:>6}",
                "symbol", "bars", "return%", "hold%", "maxDD%", "sharpe", "trades", "win%"
            );
            let mut problems = Vec::new();
            for i in &settings.instruments {
                match desk.backtest(&i.symbol, settings.timeframe, None, Tested::Followed) {
                    Ok(r) => {
                        let s = r.report.stats;
                        println!(
                            "{:<9} {:>6} {:>9.1} {:>9.1} {:>8.1} {:>7.2} {:>7} {:>6.0}",
                            i.symbol.to_string(),
                            s.bars,
                            s.total_return_pct,
                            s.buy_hold_pct,
                            s.max_drawdown_pct,
                            s.sharpe,
                            s.trades,
                            s.win_rate_pct
                        );
                    }
                    Err(e) => problems.push((i.symbol.to_string(), e)),
                }
            }
            Ok(report(&problems))
        }
        Command::Rotation { offline } => {
            let problems = if offline { Vec::new() } else { desk.update_rotation()?.problems };
            let view = desk.rotation()?;
            for r in &view.ranks {
                let score = r.score_pct.map_or("–".into(), |s| format!("{s:.1}%"));
                println!("{:<6} {score:>7} {}", r.symbol.to_string(), if r.held { "held" } else { "" });
            }
            match &view.held {
                Some(held) => println!(
                    "{}",
                    describe_rotation(&Entry { month: view.month, at: Default::default(), shares: view.shares, held: held.clone() })
                ),
                None => println!("Candles from before {} are missing.", view.month),
            }
            for (name, track) in [("Backtest", &view.backtest), ("On record", &view.result)] {
                if let Some(from) = track.from {
                    println!(
                        "{name} from {from}: {:.1}% a year, worst drop {:.1}%. Holding {}: {:.1}% a year, worst drop {:.1}%",
                        track.yearly_pct, track.worst_drop_pct, view.settings.symbols[0], track.hold_yearly_pct, track.hold_worst_drop_pct
                    );
                }
            }
            Ok(report(&problems))
        }
        Command::Score { horizon } => {
            let view = desk.scorecard(horizon)?;
            for (label, group) in [("agreed", &view.card.agreed), ("disagreed", &view.card.disagreed)] {
                println!("Claude {label}: {} signals, mean {}-candle return {:.2}%", group.count, view.card.horizon, group.mean_pct);
            }
            if !view.conclusive {
                println!("Too few signals to draw a conclusion.");
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let desk = signaldesk_infrastructure::desk(&cli.folder);
    run(&desk, cli.command).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    })
}
