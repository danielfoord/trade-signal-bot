//! The New York session, 09:30 to 16:00, in candles that have UTC times.

use crate::market::{Series, Timeframe};
use chrono::{Datelike, NaiveDate, NaiveDateTime, TimeDelta, Weekday};

/// From open to close, in minutes. Days that close early aren't known.
pub const LENGTH: i32 = 390;

/// Summer time runs from the second Sunday of March to the first of November, at 02:00 New York time.
fn new_york(utc: NaiveDateTime) -> NaiveDateTime {
    let winter = utc - TimeDelta::hours(5);
    let sunday = |month, n| NaiveDate::from_weekday_of_month_opt(winter.year(), month, Weekday::Sun, n).and_then(|d| d.and_hms_opt(2, 0, 0));
    let (Some(from), Some(to)) = (sunday(3, 2), sunday(11, 1)) else { return winter };
    // The end is given in summer time, an hour ahead.
    if winter >= from && winter < to - TimeDelta::hours(1) { winter + TimeDelta::hours(1) } else { winter }
}

/// The minutes from the open to the start of a bar, or -1 outside the session.
fn minute(utc: NaiveDateTime) -> i32 {
    let local = new_york(utc);
    let since = (local - local.date().and_time(Default::default())).num_minutes() as i32 - (9 * 60 + 30);
    let weekend = matches!(local.weekday(), Weekday::Sat | Weekday::Sun);
    if weekend || !(0..LENGTH).contains(&since) { -1 } else { since }
}

pub fn minutes(series: &Series) -> Vec<i32> {
    series.candles().iter().map(|c| minute(c.time)).collect()
}

/// The start of the last bar but one: decided at its close, a position is closed at the open of the last.
pub fn last_minute(timeframe: Timeframe) -> i32 {
    LENGTH - 2 * timeframe.duration().num_minutes() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(month: u32, day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap().and_hms_opt(hour, minute, 0).unwrap()
    }

    #[test]
    fn the_open_moves_with_summer_time() {
        // Friday before and Monday after the change on 8 March, and the same around 1 November.
        for (month, day, hour) in [(3, 6, 14), (3, 9, 13), (10, 30, 13), (11, 2, 14)] {
            assert_eq!((minute(at(month, day, hour, 30)), minute(at(month, day, hour, 15))), (0, -1), "{month}/{day}");
        }
        assert_eq!((minute(at(7, 1, 19, 45)), minute(at(7, 1, 20, 0))), (375, -1));
        assert_eq!(minute(at(7, 4, 14, 0)), -1);
        assert_eq!(last_minute(Timeframe::M15), 360);
    }
}
