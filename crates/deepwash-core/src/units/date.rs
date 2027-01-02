use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SECONDS_IN_A_DAY: u64 = 24 * 60 * 60;
const SECONDS_IN_A_MINUTE: u64 = 60;
const DAYS_BEFORE_1970: i64 = 719_468;
const DAYS_IN_400_YEARS: i64 = 146_097;

pub fn format_date(time: SystemTime) -> String {
    format!("{} UTC", write_to_the_minute(count_seconds(time)))
}

pub fn format_date_with_seconds(time: SystemTime) -> String {
    let seconds = count_seconds(time);
    let second = seconds % SECONDS_IN_A_MINUTE;
    format!("{}:{second:02} UTC", write_to_the_minute(seconds))
}

fn count_seconds(time: SystemTime) -> u64 {
    let elapsed = time.duration_since(UNIX_EPOCH);
    elapsed.unwrap_or(Duration::ZERO).as_secs()
}

fn write_to_the_minute(seconds: u64) -> String {
    let days = i64::try_from(seconds / SECONDS_IN_A_DAY).unwrap_or_default();
    let (year, month, day) = find_calendar_date(days);
    let minutes = seconds % SECONDS_IN_A_DAY / SECONDS_IN_A_MINUTE;
    let (hour, minute) = (minutes / 60, minutes % 60);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

fn find_calendar_date(days_since_1970: i64) -> (i64, i64, i64) {
    let days = days_since_1970 + DAYS_BEFORE_1970;
    let period = days.div_euclid(DAYS_IN_400_YEARS);
    let day_of_period = days.rem_euclid(DAYS_IN_400_YEARS);
    let year_of_period = (day_of_period - day_of_period / 1_460 + day_of_period / 36_524
        - day_of_period / 146_096)
        / 365;
    let day_of_year =
        day_of_period - (365 * year_of_period + year_of_period / 4 - year_of_period / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = (month_from_march + 2) % 12 + 1;
    let year = year_of_period + period * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests;
