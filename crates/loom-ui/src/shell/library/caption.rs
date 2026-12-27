use std::time::SystemTime;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

const DATE_CAPTION_FORMAT: &str = "%A · %b %-d";

pub(in crate::shell) fn home_caption(now: SystemTime, zone: TimeZone) -> Option<String> {
    let now = Timestamp::try_from(now).ok()?;
    Some(date_caption(now.to_zoned_datetime(zone).date()))
}

fn date_caption(date: Date) -> String {
    date.strftime(DATE_CAPTION_FORMAT)
        .to_string()
        .to_uppercase()
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use jiff::tz::{TimeZone, offset};

    use super::home_caption;

    #[test]
    fn the_caption_names_the_local_day() {
        for (hours, caption) in [
            (-1, "WEDNESDAY · DEC 31"),
            (0, "THURSDAY · JAN 1"),
            (14, "THURSDAY · JAN 1"),
        ] {
            assert_eq!(
                home_caption(UNIX_EPOCH, TimeZone::fixed(offset(hours))).as_deref(),
                Some(caption)
            );
        }
    }
}
