use std::time::{SystemTime, UNIX_EPOCH};

const SECONDS_PER_DAY: u64 = 86_400;
const DAYS_PER_WEEK: i64 = 7;
const EPOCH_WEEKDAY: i64 = 4;
const EPOCH_ERA_OFFSET: i64 = 719_468;
const DAYS_IN_ERA: i64 = 146_097;
const YEARS_PER_ERA: i64 = 400;
const DAYS_PER_FOUR_YEARS: i64 = 1_460;
const DAYS_PER_CENTURY: i64 = 36_524;
const DAYS_PER_FOUR_CENTURIES: i64 = 146_096;
const DAYS_PER_YEAR: i64 = 365;
const CIVIL_ERA_SHIFT: i64 = 4;
const CIVIL_CENTURY_SHIFT: i64 = 100;
const CIVIL_MARCH_SHIFT: i64 = 10;
const CIVIL_MARCH_OFFSET: i64 = 3;
const CIVIL_SEPTEMBER_SHIFT: i64 = 9;
const CIVIL_MONTH_FACTOR: i64 = 5;
const CIVIL_MONTH_BIAS: i64 = 2;
const CIVIL_MONTH_DIVISOR: i64 = 153;
const CIVIL_YEAR_CUTOFF: i64 = 2;

fn days_since_epoch(now: SystemTime) -> i64 {
    match now.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_secs() / SECONDS_PER_DAY).unwrap_or(0),
        Err(error) => -i64::try_from(error.duration().as_secs() / SECONDS_PER_DAY).unwrap_or(0),
    }
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + EPOCH_ERA_OFFSET;
    let era = (if z >= 0 { z } else { z - (DAYS_IN_ERA - 1) }) / DAYS_IN_ERA;
    let doe = z - era * DAYS_IN_ERA;
    let yoe = (doe - doe / DAYS_PER_FOUR_YEARS + doe / DAYS_PER_CENTURY
        - doe / DAYS_PER_FOUR_CENTURIES)
        / DAYS_PER_YEAR;
    let y = yoe + era * YEARS_PER_ERA;
    let doy = doe - (DAYS_PER_YEAR * yoe + yoe / CIVIL_ERA_SHIFT - yoe / CIVIL_CENTURY_SHIFT);
    let mp = (CIVIL_MONTH_FACTOR * doy + CIVIL_MONTH_BIAS) / CIVIL_MONTH_DIVISOR;
    let day = doy - (CIVIL_MONTH_DIVISOR * mp + CIVIL_MONTH_BIAS) / CIVIL_MONTH_FACTOR + 1;
    let month = if mp < CIVIL_MARCH_SHIFT {
        mp + CIVIL_MARCH_OFFSET
    } else {
        mp - CIVIL_SEPTEMBER_SHIFT
    };
    let year = y + i64::from(month <= CIVIL_YEAR_CUTOFF);
    (year, month, day)
}

fn weekday_name(weekday: i64) -> &'static str {
    match weekday {
        0 => "SUNDAY",
        1 => "MONDAY",
        2 => "TUESDAY",
        3 => "WEDNESDAY",
        4 => "THURSDAY",
        5 => "FRIDAY",
        6 => "SATURDAY",
        _ => "",
    }
}

fn month_name(month: i64) -> &'static str {
    match month {
        1 => "JAN",
        2 => "FEB",
        3 => "MAR",
        4 => "APR",
        5 => "MAY",
        6 => "JUN",
        7 => "JUL",
        8 => "AUG",
        9 => "SEP",
        10 => "OCT",
        11 => "NOV",
        12 => "DEC",
        _ => "",
    }
}

pub(super) fn home_caption(now: SystemTime) -> String {
    let days = days_since_epoch(now);
    let weekday = weekday_name((days + EPOCH_WEEKDAY).rem_euclid(DAYS_PER_WEEK));
    let (_, month, day) = civil_from_days(days);
    format!("{weekday} · {} {day}", month_name(month))
}
