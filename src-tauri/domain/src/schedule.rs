//! When to look again: shortly after each candle closes.

use crate::market::Timeframe;
use chrono::{Datelike, NaiveDateTime, NaiveTime, TimeDelta, Timelike};

/// Data providers need a moment to finish a candle.
const GRACE_SECONDS: i64 = 90;
/// Daily candles of US stocks are done by then, all year round.
const DAILY_HOUR: u32 = 22;

/// The next time, UTC, at which a new candle should be there.
pub fn next_run(timeframe: Timeframe, now: NaiveDateTime) -> NaiveDateTime {
    let grace = TimeDelta::seconds(GRACE_SECONDS);
    let midnight = now.date().and_time(NaiveTime::MIN);
    let step = match timeframe {
        Timeframe::D1 | Timeframe::W1 => {
            let mut at = midnight + TimeDelta::hours(DAILY_HOUR.into()) + grace;
            let fits = |at: NaiveDateTime| {
                at > now && (timeframe == Timeframe::D1 && at.weekday().number_from_monday() <= 5 || at.weekday().number_from_monday() == 5)
            };
            while !fits(at) {
                at += TimeDelta::days(1);
            }
            return at;
        }
        within_a_day => within_a_day.duration().num_seconds(),
    };
    let since = i64::from(now.num_seconds_from_midnight()) - GRACE_SECONDS;
    midnight + TimeDelta::seconds((since.div_euclid(step) + 1) * step) + grace
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn just_after_each_close() {
        assert_eq!(next_run(Timeframe::M15, at("2026-12-23 10:07:00")), at("2026-12-23 10:16:30"));
        assert_eq!(next_run(Timeframe::M15, at("2026-12-23 10:15:10")), at("2026-12-23 10:16:30"));
        assert_eq!(next_run(Timeframe::H1, at("2026-12-23 10:01:30")), at("2026-12-23 11:01:30"));
        assert_eq!(next_run(Timeframe::H4, at("2026-12-23 23:59:00")), at("2026-12-24 00:01:30"));
        assert_eq!(next_run(Timeframe::H1, at("2026-12-23 00:00:05")), at("2026-12-23 00:01:30"));
    }

    #[test]
    fn a_minute_is_shorter_than_the_wait_for_it() {
        // The candle that closed at 10:06 is there from 10:07:30, when the next one has closed too.
        assert_eq!(next_run(Timeframe::M1, at("2026-12-23 10:07:00")), at("2026-12-23 10:07:30"));
        assert_eq!(next_run(Timeframe::M1, at("2026-12-23 10:07:30")), at("2026-12-23 10:08:30"));
        assert_eq!(next_run(Timeframe::M30, at("2026-12-23 10:07:00")), at("2026-12-23 10:31:30"));
    }

    #[test]
    fn days_skip_the_weekend_and_weeks_end_on_friday() {
        // 25 December 2026 is a Friday.
        assert_eq!(next_run(Timeframe::D1, at("2026-12-25 23:00:00")), at("2026-12-28 22:01:30"));
        assert_eq!(next_run(Timeframe::D1, at("2026-12-23 09:00:00")), at("2026-12-23 22:01:30"));
        assert_eq!(next_run(Timeframe::W1, at("2026-12-23 09:00:00")), at("2026-12-25 22:01:30"));
    }
}
