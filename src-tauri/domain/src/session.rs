//! The trading days of the New York and London stock exchanges, in candles that have UTC times.

use crate::{
    market::{Series, Timeframe},
    portable::session::trading_day,
};
use serde::{Deserialize, Serialize};

/// Whose hours a strategy goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Session {
    #[default]
    NewYork,
    London,
}

impl Session {
    pub fn name(self) -> &'static str {
        match self {
            Self::NewYork => "New York",
            Self::London => "London",
        }
    }
}

/// What the clock says about each candle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Clock {
    /// The minutes since the session opened, or -1 outside it.
    pub session: Vec<i32>,
    /// Whether it is too late to hold a position.
    pub over: Vec<bool>,
    /// The number of its day.
    pub days: Vec<i32>,
}

pub fn of(series: &Series, timeframe: Timeframe, session: Session) -> Clock {
    let times: Vec<i32> = series.candles().iter().map(|c| (c.time.and_utc().timestamp() / 60) as i32).collect();
    let n = times.len();
    let mut clock = Clock { session: vec![0; n], over: vec![false; n], days: vec![0; n] };
    let minutes = timeframe.duration().num_minutes() as i32;
    trading_day(&times, minutes, session == Session::London, &mut clock.session, &mut clock.over, &mut clock.days);
    clock
}

#[cfg(test)]
mod tests {
    use crate::portable::session::{
        date_of, day_of, from_new_york, london, london_session_length, new_york, session_length, trading_day, weekday,
    };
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

    /// The exchange's own list: https://www.londonstockexchange.com/equities-trading/business-days, read on 25 December
    /// 2026. It no longer shows the days before that, which are from https://www.gov.uk/bank-holidays.
    const LONDON_CLOSED: [i32; 24] = [
        20260101, 20260403, 20260406, 20260504, 20260525, 20260831, 20261225, 20261228, 20270101, 20270326, 20270329, 20270503, 20270531,
        20270830, 20271227, 20271228, 20280103, 20280414, 20280417, 20280501, 20280529, 20280828, 20281225, 20281226,
    ];
    const LONDON_HALF: [i32; 6] = [20261224, 20261231, 20271224, 20271231, 20281222, 20281229];

    #[test]
    fn londons_days_are_as_its_exchange_publishes_them() {
        for day in day_of(2026, 1, 1)..day_of(2029, 1, 2) {
            let date = date_of(day);
            let expected = match () {
                _ if [0, 6].contains(&weekday(day)) || LONDON_CLOSED.contains(&date) || date == 20290101 => 0,
                _ if LONDON_HALF.contains(&date) => 270,
                _ => 510,
            };
            assert_eq!(london_session_length(day), expected, "{date}");
        }
    }

    #[test]
    fn london_opens_at_eight_by_its_own_clock() {
        let at = |month, day, hour, minute| (day_of(2026, month, day) * 24 + hour) * 60 + minute;
        let look = |time| {
            let (mut session, mut over, mut days) = ([0], [false], [0]);
            trading_day(&[time], 15, true, &mut session, &mut over, &mut days);
            (session[0], over[0])
        };
        // Before and after the changes on 29 March and 25 October, when New York has already changed or hasn't yet.
        for (month, day, hour) in [(3, 27, 8), (3, 30, 7), (10, 23, 7), (10, 26, 8)] {
            assert_eq!((look(at(month, day, hour, 0)), look(at(month, day, hour - 1, 45))), ((0, false), (-1, true)), "{month}/{day}");
        }
        assert_eq!((london(at(3, 29, 1, 0)) - at(3, 29, 1, 0), london(at(10, 25, 1, 0)) - at(10, 25, 1, 0)), (60, 0));
        assert_eq!((look(at(7, 1, 14, 45)), look(at(7, 1, 15, 0)), look(at(7, 1, 15, 30))), ((465, false), (480, true), (-1, true)));
        assert_eq!((look(at(12, 24, 11, 45)), look(at(12, 24, 12, 0)), look(at(12, 24, 12, 30))), ((225, false), (240, true), (-1, true)));
    }

    #[test]
    fn a_day_changes_at_five_in_new_york_and_the_week_starts_on_sunday_evening() {
        let day = |month, date, hour, minute| {
            let (mut session, mut over, mut days) = ([0], [false], [0]);
            let time = from_new_york((day_of(2026, month, date) * 24 + hour) * 60 + minute);
            trading_day(&[time], 15, false, &mut session, &mut over, &mut days);
            days[0]
        };
        for month in [1, 7] {
            assert_eq!((day(month, 6, 16, 45), day(month, 6, 17, 0)), (day_of(2026, month, 6), day_of(2026, month, 7)));
        }
        // Sunday 4 January belongs to Monday.
        assert_eq!(day(1, 4, 17, 0), day(1, 5, 12, 0));
    }

    #[test]
    fn new_york_time_goes_back_to_utc() {
        let twice = new_york((day_of(2026, 11, 1) * 24 + 5) * 60);
        for utc in (day_of(2026, 1, 1) * 96..day_of(2027, 1, 1) * 96).map(|quarter| quarter * 15) {
            let time = new_york(utc);
            // The hour that comes twice is the only one that can't be told.
            let back = from_new_york(time);
            assert!(back == utc || (twice..twice + 60).contains(&time) && back == utc + 60, "{utc}");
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
        let at = |month, day, hour, minute| (day_of(2026, month, day) * 24 + hour) * 60 + minute;
        let look = |time| {
            let (mut session, mut over, mut days) = ([0], [false], [0]);
            trading_day(&[time], 15, false, &mut session, &mut over, &mut days);
            (session[0], over[0])
        };
        // The days before and after the change on 8 March, and the same around 1 November.
        for (month, day, hour) in [(3, 6, 14), (3, 9, 13), (10, 30, 13), (11, 2, 14)] {
            assert_eq!((look(at(month, day, hour, 30)), look(at(month, day, hour, 15))), ((0, false), (-1, true)), "{month}/{day}");
        }
        // To the minute: 02:00 becomes 03:00, and 02:00 becomes 01:00.
        let local = |month, day, hour, minute| new_york(at(month, day, hour, minute));
        assert_eq!((local(3, 8, 7, 0) - local(3, 8, 6, 59), local(11, 1, 6, 0) - local(11, 1, 5, 59)), (61, -59));
        assert_eq!((look(at(7, 1, 19, 15)), look(at(7, 1, 19, 30)), look(at(7, 1, 20, 0))), ((345, false), (360, true), (-1, true)));
        assert_eq!((look(at(11, 27, 17, 15)), look(at(11, 27, 17, 30)), look(at(11, 27, 18, 0))), ((165, false), (180, true), (-1, true)));
    }
}
