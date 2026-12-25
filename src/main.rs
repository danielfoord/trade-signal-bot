mod backtest;
mod claude;
mod config;
mod data;
mod indicators;
mod signal;
mod strategy;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use config::{Config, Instrument, Interval};
use serde_json::json;
use signal::Signal;
use std::{collections::HashMap, env, path::PathBuf};
use strategy::Stance;

/// Trade signals for stocks, forex and commodities. Alerts only.
#[derive(Parser)]
struct Cli {
    #[arg(long, default_value = "config.toml")]
    config: PathBuf,
    /// Candle cache directory.
    #[arg(long, default_value = "data")]
    data: PathBuf,
    /// Candle length; overrides `interval` in the config file.
    #[arg(long)]
    interval: Option<Interval>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Download candles (needs TWELVEDATA_API_KEY).
    Fetch,
    /// Write synthetic candles for an offline trial. Not market data.
    DemoData,
    /// Backtest the rule, over all history and the most recent 30%.
    Backtest,
    /// Produce signals for the latest completed bar (needs ANTHROPIC_API_KEY unless --no-claude).
    Signal {
        #[arg(long)]
        no_claude: bool,
        #[arg(long, default_value = "signals.jsonl")]
        journal: PathBuf,
    },
    /// Compare outcomes of signals Claude agreed and disagreed with.
    Score {
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..))]
        horizon: u32,
        #[arg(long, default_value = "signals.jsonl")]
        journal: PathBuf,
    },
}

fn secret(name: &str) -> Result<String> {
    env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .with_context(|| format!("set {name}"))
}

/// Runs `f` for every instrument; one failure does not stop the others.
fn for_each(cfg: &Config, mut f: impl FnMut(&Instrument) -> Result<()>) -> Result<()> {
    let mut failed = 0;
    for inst in &cfg.instruments {
        if let Err(e) = f(inst) {
            eprintln!("{}: {e:#}", inst.symbol);
            failed += 1;
        }
    }
    if failed > 0 {
        bail!("{failed} instrument(s) failed");
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut cfg = Config::load(&cli.config)?;
    cfg.interval = cli.interval.unwrap_or(cfg.interval);
    let interval = cfg.interval;
    let path = |symbol: &str| data::cache_path(&cli.data, symbol, interval);
    let load = |symbol: &str| data::load(&path(symbol));

    match cli.command {
        Command::Fetch => {
            let key = secret("TWELVEDATA_API_KEY")?;
            for_each(&cfg, |inst| {
                let candles = data::fetch(inst, interval, cfg.history, &key)?;
                data::save(&path(&inst.symbol), &candles)?;
                println!("{}: {} bars", inst.symbol, candles.len());
                Ok(())
            })
        }
        Command::DemoData => for_each(&cfg, |inst| {
            let path = path(&inst.symbol);
            if path.exists() {
                bail!("{} exists; use another --data directory", path.display());
            }
            data::save(&path, &data::synthetic(&inst.symbol, interval, cfg.history))?;
            println!("{}: synthetic data written (NOT market data)", inst.symbol);
            Ok(())
        }),
        Command::Backtest => {
            println!("interval: {}", interval.name());
            println!(
                "{:<9} {:<7} {:>6} {:>9} {:>9} {:>8} {:>7} {:>7} {:>6}",
                "symbol",
                "period",
                "bars",
                "return%",
                "hold%",
                "maxDD%",
                "sharpe",
                "trades",
                "win%"
            );
            for_each(&cfg, |inst| {
                let c = load(&inst.symbol)?;
                let st = strategy::stances(&c, cfg.strategy, inst.market.can_short());
                for (label, from) in [("all", cfg.strategy.slow), ("recent", c.len() * 7 / 10)] {
                    let s = backtest::run(&c, &st, inst, interval, from);
                    println!(
                        "{:<9} {:<7} {:>6} {:>9.1} {:>9.1} {:>8.1} {:>7.2} {:>7} {:>6.0}",
                        inst.symbol,
                        label,
                        s.bars,
                        s.total_return_pct,
                        s.buy_hold_pct,
                        s.max_drawdown_pct,
                        s.sharpe,
                        s.trades,
                        s.win_rate_pct
                    );
                }
                Ok(())
            })
        }
        Command::Signal { no_claude, journal } => {
            let key = if no_claude {
                None
            } else {
                Some(secret("ANTHROPIC_API_KEY")?)
            };
            let webhook = env::var("WEBHOOK_URL").ok().filter(|v| !v.is_empty());
            let seen = signal::read_journal(&journal)?;
            for_each(&cfg, |inst| {
                let c = load(&inst.symbol)?;
                let st = strategy::stances(&c, cfg.strategy, inst.market.can_short());
                let last = c.last().context("no candles")?;
                if c.len() <= cfg.strategy.slow {
                    bail!("need more than {} bars", cfg.strategy.slow);
                }
                if seen.iter().any(|s| {
                    s.symbol == inst.symbol && s.interval == interval && s.time == last.time
                }) {
                    println!("{}: {} already journalled", inst.symbol, last.time);
                    return Ok(());
                }
                let stale = (chrono::Utc::now().naive_utc() - last.time).num_days();
                if stale > 5.max(2 * interval.duration().num_days()) {
                    eprintln!("warning: {} data is {stale} days old", inst.symbol);
                }
                let stance = st[st.len() - 1];
                let previous: Stance = st[st.len() - 2];
                // Only a new position needs a review; this also limits API cost.
                let opens = stance != previous && stance != Stance::Flat;
                let review = match &key {
                    Some(key) if opens => Some(claude::review(
                        &cfg.model,
                        key,
                        &snapshot(&cfg, inst, &c, &st),
                    )?),
                    _ => None,
                };
                let (action, vetoed) = signal::decide(previous, stance, review.as_ref());
                let sig = Signal {
                    symbol: inst.symbol.clone(),
                    interval,
                    time: last.time,
                    close: last.close,
                    stance,
                    action,
                    vetoed,
                    review,
                };
                let message = describe(&sig);
                println!("{message}\n");
                signal::append(&journal, &sig)?;
                if let Some(url) = &webhook {
                    send_alert(url, &message)?;
                }
                Ok(())
            })
        }
        Command::Score { horizon, journal } => {
            let entries = signal::read_journal(&journal)?;
            let mut candles = HashMap::new();
            for_each(&cfg, |inst| {
                candles.insert(inst.symbol.clone(), load(&inst.symbol)?);
                Ok(())
            })?;
            let (agree, disagree) = signal::score(interval, &entries, &candles, horizon as usize);
            for (label, g) in [("agreed", agree), ("disagreed", disagree)] {
                println!(
                    "Claude {label}: {} signals, mean {horizon}-bar return {:.2}%",
                    g.count, g.mean_pct
                );
            }
            Ok(())
        }
    }
}

/// Everything Claude sees. All numbers are computed here.
fn snapshot(
    cfg: &Config,
    inst: &Instrument,
    c: &[data::Candle],
    st: &[Stance],
) -> serde_json::Value {
    let closes: Vec<f64> = c.iter().map(|x| x.close).collect();
    let i = c.len() - 1;
    let p = cfg.strategy;
    json!({
        "symbol": inst.symbol,
        "interval": cfg.interval.name(),
        "as_of": c[i].time,
        "rule_target": st[i],
        "rule_previous": st[i - 1],
        "close": c[i].close,
        "fast_sma": indicators::sma(&closes, p.fast)[i],
        "slow_sma": indicators::sma(&closes, p.slow)[i],
        "rsi": indicators::rsi(&closes, p.rsi_period)[i],
        "atr_14": indicators::atr(c, 14)[i],
        "last_30_bars": &c[c.len().saturating_sub(30)..],
        "backtest_recent_30pct": backtest::run(c, st, inst, cfg.interval, c.len() * 7 / 10),
    })
}

fn describe(s: &Signal) -> String {
    let mut text = format!(
        "{} [{}] {:?} (target {:?}) at close {:.5}, bar {}",
        s.symbol,
        s.interval.name(),
        s.action,
        s.stance,
        s.close,
        s.time
    );
    if s.vetoed {
        text += " [new position vetoed by Claude]";
    }
    if let Some(r) = &s.review {
        text += &format!(
            "\n  Claude: {:?}, {} confidence. {}\n  Invalid if: {}\n  Risks: {}",
            r.verdict,
            r.confidence,
            r.rationale,
            r.invalidation,
            r.risks.join("; ")
        );
    }
    text
}

/// Slack reads "text", Discord reads "content".
fn send_alert(url: &str, message: &str) -> Result<()> {
    let short: String = message.chars().take(1900).collect();
    reqwest::blocking::Client::new()
        .post(url)
        .json(&json!({"text": short, "content": short}))
        .send()
        .and_then(|r| r.error_for_status())
        // The URL is a secret, so keep it out of error messages.
        .map_err(|e| e.without_url())?;
    Ok(())
}
