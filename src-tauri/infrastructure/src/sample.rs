//! Made-up candles for trying the app without a data key. The same symbol always gives the same ones.

use chrono::{Datelike, NaiveDateTime, NaiveTime, TimeDelta, Weekday};
use signaldesk_application::ports::SampleData;
use signaldesk_domain::market::{Candle, Series, Symbol, Timeframe};

pub struct Sample;

impl SampleData for Sample {
    fn series(&self, symbol: &Symbol, timeframe: Timeframe, count: usize, now: NaiveDateTime) -> Series {
        let mut seed = symbol.as_str().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        // Times first, backwards from the last candle that has closed.
        let step = timeframe.duration();
        let midnight = now.date().and_time(NaiveTime::MIN);
        let mut time = match timeframe {
            Timeframe::W1 => midnight - TimeDelta::days(i64::from(now.weekday().num_days_from_monday()) + 7),
            _ => midnight + step * ((now - midnight).num_seconds() / step.num_seconds()) as i32 - step,
        };
        let mut times = Vec::with_capacity(count);
        while times.len() < count {
            if timeframe == Timeframe::W1 || !matches!(time.weekday(), Weekday::Sat | Weekday::Sun) {
                times.push(time);
            }
            time -= step;
        }
        times.reverse();
        let mut price = 100.0;
        Series::new(
            times
                .into_iter()
                .filter_map(|time| {
                    let open = price;
                    price = open * (1.0 + (random() - 0.495) * 0.03);
                    let high = open.max(price) * (1.0 + random() * 0.008);
                    let low = open.min(price) * (1.0 - random() * 0.008);
                    let volume = (3.0e6 + random() * 5.0e6).round();
                    Candle::new(time, open, high, low, price).ok().map(|c| c.with_volume(volume))
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_candles_up_to_now_the_same_every_time() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap().and_hms_opt(10, 40, 0).unwrap();
        let symbol = Symbol::new("AAPL").unwrap();
        for timeframe in Timeframe::ALL {
            let series = Sample.series(&symbol, timeframe, 300, now);
            assert_eq!(series.len(), 300, "{timeframe:?}");
            assert!(series.last().unwrap().is_closed(timeframe, now), "{timeframe:?}");
            assert_eq!(series, Sample.series(&symbol, timeframe, 300, now));
        }
    }
}
