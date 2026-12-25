//! Candles from Twelve Data.

use crate::http::{client, failed};
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde_json::Value;
use signaldesk_application::{PortError, ports::MarketData};
use signaldesk_domain::market::{AssetClass, Candle, Instrument, Timeframe};

pub struct TwelveData {
    base: String,
}

impl Default for TwelveData {
    fn default() -> Self {
        Self { base: "https://api.twelvedata.com".into() }
    }
}

/// "2026-01-31" for days and weeks, "2026-01-31 14:30:00" within a day.
fn time(text: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
        .ok()
        .or_else(|| text.parse::<NaiveDate>().ok().map(|d| d.and_time(NaiveTime::MIN)))
}

fn parse(body: &Value) -> Result<Vec<Candle>, PortError> {
    let Some(values) = body["values"].as_array() else {
        return Err(PortError(format!("Twelve Data: {}", body["message"].as_str().unwrap_or("no candles in the answer"))));
    };
    values
        .iter()
        .map(|v| {
            let bad = || PortError(format!("Twelve Data: a candle can't be read: {v}"));
            let price = |key: &str| v[key].as_str().and_then(|s| s.parse::<f64>().ok()).ok_or_else(bad);
            let at = v["datetime"].as_str().and_then(time).ok_or_else(bad)?;
            let volume = v["volume"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            Candle::new(at, price("open")?, price("high")?, price("low")?, price("close")?)
                .map(|c| c.with_volume(volume))
                .map_err(|e| PortError(format!("Twelve Data: {e}")))
        })
        .collect()
}

impl MarketData for TwelveData {
    fn fetch(&self, key: &str, instrument: &Instrument, timeframe: Timeframe, count: usize) -> Result<Vec<Candle>, PortError> {
        let count = count.to_string();
        let mut query = vec![
            ("symbol", instrument.symbol.as_str()),
            ("interval", timeframe.name()),
            ("timezone", "UTC"),
            ("outputsize", count.as_str()),
            ("order", "asc"),
        ];
        // Splits and dividends would look like falls.
        if instrument.class == AssetClass::Stock {
            query.push(("adjust", "all"));
        }
        let response = client(30)?
            .get(format!("{}/time_series", self.base))
            .header("Authorization", format!("apikey {key}"))
            .query(&query)
            .send()
            .map_err(|e| failed("Twelve Data", e))?;
        parse(&response.json().map_err(|e| failed("Twelve Data", e))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server;
    use signaldesk_domain::market::{Costs, Symbol};

    fn instrument() -> Instrument {
        Instrument { symbol: Symbol::new("AAPL").unwrap(), class: AssetClass::Stock, strategy: None, short: None, costs: Costs::default() }
    }

    #[test]
    fn it_asks_for_adjusted_candles_and_reads_them() {
        let body = r#"{"values":[{"datetime":"2026-01-02","open":"1","high":"2","low":"0.5","close":"1.5","volume":"1200"},
            {"datetime":"2026-01-02 10:00:00","open":"1","high":"2","low":"0.5","close":"1.5"}]}"#;
        let (base, served) = server::once(200, body);
        let candles = TwelveData { base }.fetch("secret", &instrument(), Timeframe::D1, 2).unwrap();
        assert_eq!(candles.len(), 2);
        assert_eq!((candles[0].volume, candles[1].volume), (1200.0, 0.0));
        let asked = served.join().unwrap();
        for part in ["symbol=AAPL", "interval=1day", "outputsize=2", "adjust=all", "apikey secret"] {
            assert!(asked.contains(part), "{part}");
        }
    }

    #[test]
    fn it_says_why_not() {
        let (base, _served) = server::once(401, r#"{"message":"bad key"}"#);
        let error = TwelveData { base }.fetch("k", &instrument(), Timeframe::D1, 2).unwrap_err();
        assert_eq!(error.0, "Twelve Data: bad key");
        assert!(parse(&serde_json::json!({"values": [{"datetime": "x"}]})).is_err());
        assert!(
            parse(&serde_json::json!({"values": [{"datetime": "2026-01-02", "open": "1", "high": "0", "low": "1", "close": "1"}]}))
                .is_err()
        );
        let closed = TwelveData { base: "http://127.0.0.1:1".into() };
        assert!(closed.fetch("k", &instrument(), Timeframe::D1, 2).unwrap_err().0.starts_with("Twelve Data: "));
    }
}
