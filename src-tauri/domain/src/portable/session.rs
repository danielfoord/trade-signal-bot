/// The date as yyyymmdd, from the days since 1970-01-01.
pub fn date_of(day: i32) -> i32 {
    let shifted: i32 = day + 719468;
    let era: i32 = shifted / 146097;
    let of_era: i32 = shifted % 146097;
    let year_of_era: i32 = (of_era - of_era / 1460 + of_era / 36524 - of_era / 146096) / 365;
    let of_year: i32 = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march: i32 = (5 * of_year + 2) / 153;
    let month: i32 = if from_march < 10 { from_march + 3 } else { from_march - 9 };
    let year: i32 = year_of_era + era * 400 + (if month <= 2 { 1 } else { 0 });
    year * 10000 + month * 100 + of_year - (153 * from_march + 2) / 5 + 1
}

/// The days since 1970-01-01.
pub fn day_of(year: i32, month: i32, date: i32) -> i32 {
    let y: i32 = if month <= 2 { year - 1 } else { year };
    let from_march: i32 = if month > 2 { month - 3 } else { month + 9 };
    let of_year: i32 = (153 * from_march + 2) / 5 + date - 1;
    let of_era: i32 = (y % 400) * 365 + (y % 400) / 4 - (y % 400) / 100 + of_year;
    (y / 400) * 146097 + of_era - 719468
}

/// 0 is Sunday.
pub fn weekday(day: i32) -> i32 {
    (day + 4) % 7
}

/// The day of Easter Sunday.
pub fn easter(year: i32) -> i32 {
    let a: i32 = year % 19;
    let b: i32 = year / 100;
    let c: i32 = year % 100;
    let h: i32 = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l: i32 = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m: i32 = (a + 11 * h + 22 * l) / 451;
    let n: i32 = h + l - 7 * m + 114;
    day_of(year, n / 31, n % 31 + 1)
}

/// Whether a holiday with a fixed date is kept on this day: the Friday before a Saturday, the Monday after a Sunday.
pub fn kept_on(day: i32, holiday: i32) -> bool {
    day == holiday || (weekday(holiday) == 6 && day == holiday - 1) || (weekday(holiday) == 0 && day == holiday + 1)
}

/// How long the New York Stock Exchange is open from 09:30 on a day, in minutes: 390, 210 on a half day, or 0. Days it
/// closed without its calendar saying so, as for a state funeral, aren't known.
pub fn session_length(day: i32) -> i32 {
    let w: i32 = weekday(day);
    if w == 0 || w == 6 {
        return 0;
    }
    let year: i32 = date_of(day) / 10000;
    let month: i32 = date_of(day) / 100 % 100;
    let date: i32 = date_of(day) % 100;
    // New Year's Day isn't moved to the Friday before, which is in the old year.
    if kept_on(day, day_of(year, 1, 1)) || kept_on(day, day_of(year, 7, 4)) || kept_on(day, day_of(year, 12, 25)) {
        return 0;
    }
    if (year >= 2022 && kept_on(day, day_of(year, 6, 19))) || day == easter(year) - 2 {
        return 0;
    }
    // Martin Luther King, Washington, Memorial Day and Labor Day.
    if w == 1 && (((month == 1 || month == 2) && date >= 15 && date <= 21) || (month == 5 && date >= 25) || (month == 9 && date <= 7)) {
        return 0;
    }
    if month == 11 && w == 4 && date >= 22 && date <= 28 {
        return 0;
    }
    if (month == 11 && w == 5 && date >= 23 && date <= 29) || (month == 7 && date == 3) || (month == 12 && date == 24) {
        return 210;
    }
    390
}

/// New York time from UTC, both in minutes since 1970. Summer time runs from the second Sunday of March to the first of
/// November, at 02:00.
pub fn new_york(utc: i32) -> i32 {
    let winter: i32 = utc - 300;
    let year: i32 = date_of(winter / 1440) / 10000;
    let march: i32 = day_of(year, 3, 1);
    let november: i32 = day_of(year, 11, 1);
    let from: i32 = (march + (7 - weekday(march)) % 7 + 7) * 1440 + 120;
    let to: i32 = (november + (7 - weekday(november)) % 7) * 1440 + 60;
    if winter >= from && winter < to {
        return winter + 60;
    }
    winter
}

/// For bars that start at these New York times: the minutes since the session opened, or -1 outside it, and whether it
/// is too late to hold a position. What is decided at a close is filled at the next open, so that is from the last bar but
/// one of the session.
pub fn trading_day(times: &[i32], bar_minutes: i32, session: &mut [i32], over: &mut [bool]) {
    for i in 0..times.len() {
        let since: i32 = times[i] % 1440 - 570;
        let length: i32 = session_length(times[i] / 1440);
        let inside: bool = since >= 0 && since < length;
        session[i] = if inside { since } else { -1 };
        over[i] = !inside || since >= length - 2 * bar_minutes;
    }
}
