//! Candles: Twelve Data download, CSV cache and synthetic demo data.
use crate::config::{Instrument, Interval, Market};
use anyhow::{Context, Result, bail, ensure};
use chrono::{Datelike, NaiveDate, NaiveDateTime, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candle {
    /// Bar open time (UTC for intraday bars).
    pub time: NaiveDateTime,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

pub fn cache_path(dir: &Path, symbol: &str, interval: Interval) -> PathBuf {
    dir.join(format!(
        "{}_{}.csv",
        symbol.replace('/', "-"),
        interval.name()
    ))
}

pub fn fetch(
    inst: &Instrument,
    interval: Interval,
    outputsize: usize,
    key: &str,
) -> Result<Vec<Candle>> {
    let size = outputsize.to_string();
    let mut query = vec![
        ("symbol", inst.symbol.as_str()),
        ("interval", interval.name()),
        ("timezone", "UTC"),
        ("outputsize", size.as_str()),
        ("order", "asc"),
    ];
    if inst.market == Market::Stock {
        query.push(("adjust", "all"));
    }
    let body: serde_json::Value = reqwest::blocking::Client::new()
        .get("https://api.twelvedata.com/time_series")
        .header("Authorization", format!("apikey {key}"))
        .query(&query)
        .send()?
        .json()
        .context("Twelve Data did not return JSON")?;
    parse_series(&body, interval, Utc::now().naive_utc())
}

/// Parses a time_series response, dropping any still-forming bar.
pub fn parse_series(
    body: &serde_json::Value,
    interval: Interval,
    now: NaiveDateTime,
) -> Result<Vec<Candle>> {
    let Some(values) = body["values"].as_array() else {
        bail!(
            "Twelve Data error: {}",
            body["message"].as_str().unwrap_or("no values in response")
        );
    };
    let mut out = Vec::with_capacity(values.len());
    for v in values {
        let num = |k: &str| -> Result<f64> {
            let n: f64 = v[k]
                .as_str()
                .with_context(|| format!("missing {k}"))?
                .parse()?;
            ensure!(n.is_finite() && n > 0.0, "bad {k}: {n}");
            Ok(n)
        };
        let time = parse_time(v["datetime"].as_str().context("missing datetime")?)?;
        if time + interval.duration() <= now {
            out.push(Candle {
                time,
                open: num("open")?,
                high: num("high")?,
                low: num("low")?,
                close: num("close")?,
            });
        }
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}

/// Accepts "2026-01-31" (daily, weekly) or "2026-01-31 14:30:00" (intraday).
fn parse_time(text: &str) -> Result<NaiveDateTime> {
    if let Ok(t) = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S") {
        return Ok(t);
    }
    let date: NaiveDate = text.parse().with_context(|| format!("bad time: {text}"))?;
    Ok(date.and_time(Default::default()))
}

pub fn save(path: &Path, candles: &[Candle]) -> Result<()> {
    let mut text = String::from("time,open,high,low,close\n");
    for c in candles {
        text += &format!("{},{},{},{},{}\n", c.time, c.open, c.high, c.low, c.close);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, text)?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Vec<Candle>> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("no data at {} (run `fetch` or `demo-data`)", path.display()))?;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        ensure!(f.len() == 5, "{}: bad line {}", path.display(), i + 1);
        out.push(Candle {
            time: parse_time(f[0])?,
            open: f[1].parse()?,
            high: f[2].parse()?,
            low: f[3].parse()?,
            close: f[4].parse()?,
        });
    }
    Ok(out)
}

/// Seeded random walk for offline testing. NOT market data.
pub fn synthetic(symbol: &str, interval: Interval, bars: usize) -> Vec<Candle> {
    let mut seed = symbol.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut time = NaiveDate::from_ymd_opt(2019, 1, 1)
        .expect("valid date")
        .and_time(Default::default());
    let mut price = 100.0;
    let mut out = Vec::with_capacity(bars);
    while out.len() < bars {
        if !matches!(time.weekday(), Weekday::Sat | Weekday::Sun) {
            let open = price;
            let close = open * (1.0 + (rand() - 0.495) * 0.03);
            out.push(Candle {
                time,
                open,
                high: open.max(close) * (1.0 + rand() * 0.008),
                low: open.min(close) * (1.0 - rand() * 0.008),
                close,
            });
            price = close;
        }
        time += interval.duration();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn drops_unfinished_bar_and_reports_errors() {
        let bar = |d: &str| json!({"datetime": d, "open": "1", "high": "2", "low": "0.5", "close": "1.5"});
        let now = parse_time("2026-01-02 11:30:00").unwrap();
        let daily = json!({"values": [bar("2026-01-02"), bar("2026-01-01")]});
        assert_eq!(parse_series(&daily, Interval::Day, now).unwrap().len(), 1);
        let hourly = json!({"values": [bar("2026-01-02 11:00:00"), bar("2026-01-02 10:00:00")]});
        let out = parse_series(&hourly, Interval::Hour1, now).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].time, parse_time("2026-01-02 10:00:00").unwrap());
        let err = parse_series(&json!({"message": "bad key"}), Interval::Day, now).unwrap_err();
        assert!(err.to_string().contains("bad key"));
    }

    #[test]
    fn csv_round_trip() {
        let path = std::env::temp_dir().join(format!("tsb-{}.csv", std::process::id()));
        let candles = synthetic("Z", Interval::Min15, 200);
        save(&path, &candles).unwrap();
        let loaded = load(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!(loaded.unwrap(), candles);
    }
}
