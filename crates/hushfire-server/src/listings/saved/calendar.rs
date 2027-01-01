//! Games as a calendar file (RFC 5545). The app writes the same for a file someone saves, in `calendarFile.ts`.

use crate::listings::protocol::ListingView;

/// The longest a line can be, in bytes (RFC 5545 section 3.1).
const LONGEST: usize = 75;

/// Text as a calendar file has it.
fn text(value: &str) -> String {
    let lines = value.replace("\r\n", "\n").replace('\r', "\n");
    let mut text = String::with_capacity(lines.len());
    for character in lines.chars() {
        match character {
            '\n' => text.push_str("\\n"),
            '\\' | ';' | ',' => text.extend(['\\', character]),
            _ => text.push(character),
        }
    }
    text
}

/// Adds a line, carried on with a space at the start of the next where it's too long.
fn push(file: &mut String, line: &str) {
    let mut size = 0;
    for character in line.chars() {
        if size + character.len_utf8() > LONGEST {
            file.push_str("\r\n ");
            size = 1;
        }
        file.push(character);
        size += character.len_utf8();
    }
    file.push_str("\r\n");
}

/// A time as one has it, by UTC, from seconds since 1970.
fn time(seconds: i64) -> String {
    let (day, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Howard Hinnant's `civil_from_days`: years start in March, so the leap day is a year's last.
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march = (5 * of_year + 2) / 153;
    let date = of_year - (153 * march + 2) / 5 + 1;
    let month = if march < 10 { march + 3 } else { march - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (second / 3_600, second / 60 % 60, second % 60);
    format!("{year:04}{month:02}{date:02}T{hour:02}{minute:02}{second:02}Z")
}

/// These games, as a calendar with a name, on an instance with this name and origin.
pub(super) fn calendar(
    name: &str,
    (instance, origin): (&str, &str),
    listings: &[ListingView],
    now: i64,
) -> String {
    let host = origin.rsplit('/').next().unwrap_or_default();
    let mut file = String::new();
    let mut line = |words: &str| push(&mut file, words);
    line("BEGIN:VCALENDAR");
    line("VERSION:2.0");
    line(&format!("PRODID:-//{}//Games//EN", text(instance)));
    line(&format!("X-WR-CALNAME:{}", text(name)));
    line("REFRESH-INTERVAL;VALUE=DURATION:PT1H");
    for listing in listings {
        let says = &listing.says;
        let page = format!("{origin}/games/{}", listing.id);
        let about = [listing.space.as_str(), &says.about, &page];
        let about: Vec<&str> = about.into_iter().filter(|part| !part.is_empty()).collect();
        let ends = listing.starts_at + i64::from(says.minutes) * 60;
        line("BEGIN:VEVENT");
        line(&format!("UID:{}@{host}", listing.id));
        line(&format!("DTSTAMP:{}", time(now)));
        line(&format!("DTSTART:{}", time(listing.starts_at)));
        line(&format!("DTEND:{}", time(ends)));
        line(&format!("SUMMARY:{}", text(&says.title)));
        if let Some(area) = &says.area {
            line(&format!("LOCATION:{}", text(area)));
        }
        line(&format!("DESCRIPTION:{}", text(&about.join("\n\n"))));
        line(&format!("URL:{page}"));
        line("END:VEVENT");
    }
    line("END:VCALENDAR");
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_by_utc() {
        for (seconds, expected) in [
            (0, "19700101T000000Z"),
            (951_782_399, "20000228T235959Z"),
            (951_782_400, "20000229T000000Z"),
            (951_868_800, "20000301T000000Z"),
            (1_799_263_800, "20270106T193000Z"),
            (1_798_761_599, "20261231T235959Z"),
        ] {
            assert_eq!(time(seconds), expected);
        }
    }

    #[test]
    fn what_a_listing_says_cant_add_lines_of_its_own() {
        let said = text("One; two, \\ three\r\nEND:VEVENT\nBEGIN:VALARM\rX");
        assert_eq!(
            said,
            "One\\; two\\, \\\\ three\\nEND:VEVENT\\nBEGIN:VALARM\\nX"
        );
    }

    #[test]
    fn no_line_is_over_75_bytes_and_no_character_is_cut() {
        let words = "🔥é火".repeat(40);
        let mut file = String::new();
        push(&mut file, &words);
        assert!(file.split("\r\n").all(|line| line.len() <= LONGEST));
        assert_eq!(file.replace("\r\n ", "").trim_end(), words);
    }
}
