//! Daily candles: Twelve Data download, CSV cache and synthetic demo data.
use crate::config::{Instrument, Market};
use anyhow::{Context, Result, bail, ensure};
use chrono::{Datelike, Days, NaiveDate, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candle {
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

pub fn cache_path(dir: &Path, symbol: &str) -> PathBuf {
    dir.join(format!("{}.csv", symbol.replace('/', "-")))
}

pub fn fetch(inst: &Instrument, outputsize: usize, key: &str) -> Result<Vec<Candle>> {
    let size = outputsize.to_string();
    let mut query = vec![
        ("symbol", inst.symbol.as_str()),
        ("interval", "1day"),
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
    parse_series(&body, Utc::now().date_naive())
}

/// Parses a time_series response, dropping today's still-forming bar.
pub fn parse_series(body: &serde_json::Value, today: NaiveDate) -> Result<Vec<Candle>> {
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
        let date: NaiveDate = v["datetime"]
            .as_str()
            .context("missing datetime")?
            .parse()?;
        if date < today {
            out.push(Candle {
                date,
                open: num("open")?,
                high: num("high")?,
                low: num("low")?,
                close: num("close")?,
            });
        }
    }
    out.sort_by_key(|c| c.date);
    out.dedup_by_key(|c| c.date);
    Ok(out)
}

pub fn save(path: &Path, candles: &[Candle]) -> Result<()> {
    let mut text = String::from("date,open,high,low,close\n");
    for c in candles {
        text += &format!("{},{},{},{},{}\n", c.date, c.open, c.high, c.low, c.close);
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
            date: f[0].parse()?,
            open: f[1].parse()?,
            high: f[2].parse()?,
            low: f[3].parse()?,
            close: f[4].parse()?,
        });
    }
    Ok(out)
}

/// Seeded random walk for offline testing. NOT market data.
pub fn synthetic(symbol: &str, bars: usize) -> Vec<Candle> {
    let mut seed = symbol.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut date = NaiveDate::from_ymd_opt(2019, 1, 1).expect("valid date");
    let mut price = 100.0;
    let mut out = Vec::with_capacity(bars);
    while out.len() < bars {
        if !matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
            let open = price;
            let close = open * (1.0 + (rand() - 0.495) * 0.03);
            out.push(Candle {
                date,
                open,
                high: open.max(close) * (1.0 + rand() * 0.008),
                low: open.min(close) * (1.0 - rand() * 0.008),
                close,
            });
            price = close;
        }
        date = date + Days::new(1);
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
        let body = json!({"values": [bar("2026-01-02"), bar("2026-01-01")]});
        let out = parse_series(&body, "2026-01-02".parse().unwrap()).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].date.to_string(), "2026-01-01");
        let err =
            parse_series(&json!({"message": "bad key"}), Utc::now().date_naive()).unwrap_err();
        assert!(err.to_string().contains("bad key"));
    }
}
