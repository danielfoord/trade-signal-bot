//! The New York Stock Exchange's trading days, in candles that have UTC times.

use crate::{
    market::{Series, Timeframe},
    portable::session::{new_york, trading_day},
};

/// For each candle, the minutes since the session opened, or -1 outside it, and whether it is too late to hold a position.
pub fn of(series: &Series, timeframe: Timeframe) -> (Vec<i32>, Vec<bool>) {
    let times: Vec<i32> = series.candles().iter().map(|c| new_york((c.time.and_utc().timestamp() / 60) as i32)).collect();
    let (mut session, mut over) = (vec![0; times.len()], vec![false; times.len()]);
    trading_day(&times, timeframe.duration().num_minutes() as i32, &mut session, &mut over);
    (session, over)
}

#[cfg(test)]
mod tests {
    use crate::portable::session::{date_of, day_of, new_york, session_length, trading_day, weekday};
    use chrono::{Datelike, NaiveDate, TimeDelta};

    /// The exchange's own list: https://www.nyse.com/markets/hours-calendars, read on 25 December 2026.
    const CLOSED: [i32; 29] = [
        20260101, 20260119, 20260216, 20260403, 20260525, 20260619, 20260703, 20260907, 20261126, 20261225, 20270101, 20270118, 20270215,
        20270326, 20270531, 20270618, 20270705, 20270906, 20271125, 20271224, 20280117, 20280221, 20280414, 20280529, 20280619, 20280704,
        20280904, 20281123, 20281225,
    ];
    const HALF: [i32; 5] = [20261127, 20261224, 20271126, 20280703, 20281124];

    #[test]
    fn every_day_of_three_years_is_as_the_exchange_publishes_it() {
        for day in day_of(2026, 1, 1)..day_of(2029, 1, 1) {
            let date = date_of(day);
            let expected = match () {
                _ if [0, 6].contains(&weekday(day)) || CLOSED.contains(&date) => 0,
                _ if HALF.contains(&date) => 210,
                _ => 390,
            };
            assert_eq!(session_length(day), expected, "{date}");
        }
    }

    #[test]
    fn dates_agree_with_the_calendar() {
        let first = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        for day in 0..30_000 {
            let date = first + TimeDelta::days(day.into());
            let (year, month, of_month) = (date.year(), date.month() as i32, date.day() as i32);
            assert_eq!(date_of(day), year * 10000 + month * 100 + of_month);
            assert_eq!((day_of(year, month, of_month), weekday(day)), (day, date.weekday().num_days_from_sunday() as i32));
        }
    }

    #[test]
    fn the_open_moves_with_summer_time_and_half_days_end_early() {
        let at = |month, day, hour, minute| new_york((day_of(2026, month, day) * 24 + hour) * 60 + minute);
        let look = |time| {
            let (mut session, mut over) = ([0], [false]);
            trading_day(&[time], 15, &mut session, &mut over);
            (session[0], over[0])
        };
        // The days before and after the change on 8 March, and the same around 1 November.
        for (month, day, hour) in [(3, 6, 14), (3, 9, 13), (10, 30, 13), (11, 2, 14)] {
            assert_eq!((look(at(month, day, hour, 30)), look(at(month, day, hour, 15))), ((0, false), (-1, true)), "{month}/{day}");
        }
        // To the minute: 02:00 becomes 03:00, and 02:00 becomes 01:00.
        assert_eq!((at(3, 8, 7, 0) - at(3, 8, 6, 59), at(11, 1, 6, 0) - at(11, 1, 5, 59)), (61, -59));
        assert_eq!((look(at(7, 1, 19, 15)), look(at(7, 1, 19, 30)), look(at(7, 1, 20, 0))), ((345, false), (360, true), (-1, true)));
        assert_eq!((look(at(11, 27, 17, 15)), look(at(11, 27, 17, 30)), look(at(11, 27, 18, 0))), ((165, false), (180, true), (-1, true)));
    }
}
