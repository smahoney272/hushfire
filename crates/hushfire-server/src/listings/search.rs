//! Finding listings: what's wanted, and which fit best.
//!
//! Visibility: what someone looks for is used to answer them and isn't kept or logged. It comes in the request's
//! body, since a filter such as "screen reader" can say something about them that an address would leave in a
//! proxy's log. Nothing is searched that a listing doesn't show: a group only its members know of isn't found by
//! its name.

use axum::Json;
use axum::extract::State;

use super::protocol::{Directory, Experience, Found, Order, Search, Talking, Wanted, When};
pub(super) use super::store::Asked;
use super::store::{self, After, Among};
use super::{Looking, PAGE};
use crate::AppState;
use crate::db::{self, TenantTx};
use crate::spaces::routes::{No, SignedIn, begin};

/// The most words that are looked for.
const MOST_WORDS: usize = 12;
/// How soon a game someone could play now starts, in seconds.
const SOON: i64 = 15 * 60;
/// A day, in seconds.
const DAY: i64 = 24 * 60 * 60;
/// How far from UTC a time zone can be, in minutes.
const FURTHEST: i16 = 14 * 60;

/// Where a page starts: when the first one was asked for, and the last listing on the one before. The time is kept
/// so that how soon a game starts doesn't move it between pages.
fn cursor(as_of: i64, last: After) -> String {
    format!("{as_of}.{}.{}.{}", last.score, last.starts_at, last.id)
}

/// What [`cursor`] made, or `None` if it didn't.
fn parse(given: &str) -> Option<(i64, After)> {
    let mut parts = given.splitn(4, '.');
    let mut time = || {
        let time: i64 = parts.next()?.parse().ok()?;
        (0..=i64::from(u32::MAX)).contains(&time).then_some(time)
    };
    let as_of = time()?;
    let score = i32::try_from(time()?).ok()?;
    let starts_at = time()?;
    let id = parts.next()?.parse().ok()?;
    let after = After {
        score,
        starts_at,
        id,
    };
    Some((as_of, after))
}

/// Words as Postgres looks for them: each at the start of one of the listing's, in any order. `None` if there
/// are none.
fn query(words: &str) -> Option<String> {
    let words = words.split(|c: char| !c.is_alphanumeric());
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .take(MOST_WORDS)
        .map(|word| format!("'{word}':*"))
        .collect();
    (!words.is_empty()).then(|| words.join(" & "))
}

/// The language a tag is for, without where it's spoken: `pt` for `pt-BR`.
fn tongue(tag: &str) -> String {
    let main = tag.split('-').next().unwrap_or(tag);
    main.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect::<String>()
        .to_lowercase()
}

/// How a listing can say people talk, for someone who wants to talk that way.
fn talked(wanted: Talking) -> Vec<Talking> {
    match wanted {
        Talking::Voice | Talking::Text => vec![wanted, Talking::Either],
        Talking::Either => vec![Talking::Either],
    }
}

/// Whom a listing can say it suits, for someone who's new or has played.
fn suited(wanted: Experience) -> Vec<Experience> {
    match wanted {
        Experience::New | Experience::Played => vec![wanted, Experience::Any],
        Experience::Any => vec![Experience::Any],
    }
}

/// From when until when a game should start, by whole days on a clock so far ahead of UTC. A day the clocks change
/// is off by the hour they change by. Soon isn't by days, but from now.
fn window(when: When, now: i64, utc_offset: i32) -> (i64, i64) {
    let ahead = i64::from(utc_offset) * 60;
    let today = (now + ahead).div_euclid(DAY);
    // The first day of 1970 was a Thursday, and Sunday is 0.
    let weekday = (today + 4).rem_euclid(7);
    let (from, until) = match when {
        When::Soon => return (now, now + SOON),
        When::Today => (0, 1),
        When::Tomorrow => (1, 2),
        When::Week => (0, 7),
        When::Weekend if weekday == 0 => (-1, 1),
        When::Weekend => (6 - weekday, 8 - weekday),
    };
    let midnight = |days: i64| (today + days) * DAY - ahead;
    (midnight(from), midnight(until))
}

impl Asked {
    pub(super) fn new(
        wanted: &Wanted,
        order: Order,
        language: &str,
        utc_offset: i16,
        as_of: i64,
    ) -> Self {
        let utc_offset = i32::from(utc_offset.clamp(-FURTHEST, FURTHEST));
        let time = |at: i64| at.clamp(0, i64::from(u32::MAX));
        let days = wanted.when.map(|when| window(when, as_of, utc_offset));
        // Postgres has no text with this in it, and no game's id has it, so nothing is found.
        let game = wanted.game.as_ref().map(|game| game.replace('\0', " "));
        Self {
            words: query(&wanted.words),
            game,
            from: wanted.from.max(days.map(|(from, _)| from)).map(time),
            until: match (wanted.until, days) {
                (Some(until), Some((_, end))) => Some(until.min(end)),
                (until, days) => until.or(days.map(|(_, end)| end)),
            }
            .map(time),
            in_person: wanted.in_person,
            costs: wanted.costs,
            free: wanted.free,
            among: Among::Everyones,
            audience: wanted.audience,
            since: None,
            minutes: wanted.minutes.map(i32::from),
            narrated: wanted.narrated,
            talking: wanted.talking.map(talked),
            experience: wanted.experience.map(suited),
            taking: wanted.taking,
            language: wanted.language.as_deref().map(tongue),
            comforts: wanted.comforts.clone(),
            ranked: order == Order::Fit,
            as_of,
            theirs: tongue(language),
            utc_offset,
        }
    }
}

/// The listings someone can see that are what's asked for, after one if it's given, each with where the next page
/// would start from it. At most so many, with whether there are more.
pub(super) async fn look(
    looking: &mut Looking<'_>,
    tx: &mut TenantTx,
    asked: &Asked,
    mut after: Option<After>,
    most: usize,
) -> Result<(Vec<(Found, After)>, bool), No> {
    let tenant = &looking.state.tenant.id;
    let mut listings = Vec::new();
    let page = i64::try_from(PAGE).unwrap_or(i64::MAX);
    loop {
        let rows = store::next(tx, tenant, looking.me, asked, after, page).await?;
        let last = rows.len() < PAGE;
        after = rows.last().map(store::Row::at);
        for row in rows {
            let (at, why) = (row.at(), row.why(asked));
            let Some(listing) = looking.shown(tx, row).await? else {
                continue;
            };
            if asked.audience.is_some_and(|only| only != listing.audience) {
                continue;
            }
            if listings.len() == most {
                return Ok((listings, true));
            }
            listings.push((Found { listing, why }, at));
        }
        if last {
            return Ok((listings, false));
        }
    }
}

/// `POST /api/listings/find`: games someone could join that are what they want, in the order they asked for.
pub(super) async fn find(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(search): Json<Search>,
) -> Result<Json<Directory>, No> {
    let mut tx = begin(&state).await?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    let started = search.after.as_deref().and_then(parse);
    let as_of = match started {
        Some((as_of, _)) => as_of,
        None => db::now(&mut tx).await?,
    };
    let after = started.map(|(_, after)| after);
    let Search {
        wanted,
        order,
        language,
        utc_offset,
        ..
    } = search;
    let asked = Asked::new(&wanted, order, &language, utc_offset, as_of);
    let (found, more) = look(&mut looking, &mut tx, &asked, after, PAGE).await?;
    // It names the last one shown, so nothing is said of any that weren't.
    let last = found.last().filter(|_| more);
    let next = last.map(|(_, at)| cursor(as_of, *at));
    let listings = found.into_iter().map(|(found, _)| found).collect();
    Ok(Json(Directory { listings, next }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60;
    /// Midnight on Friday 8 January 2027, by UTC.
    const FRIDAY: i64 = 1_799_366_400;

    /// The days a choice covers, from midnight on that Friday, seen some hours after it.
    fn days(when: When, hours: i64, utc_offset: i32) -> (i64, i64) {
        let (from, until) = window(when, FRIDAY + hours * HOUR, utc_offset);
        let day = |at: i64| {
            let local = at + i64::from(utc_offset) * 60 - FRIDAY;
            assert_eq!(local % DAY, 0, "{when:?} isn't at midnight");
            local / DAY
        };
        (day(from), day(until))
    }

    #[test]
    fn days_are_whole_ones_by_their_clock() {
        assert_eq!(days(When::Today, 15, 0), (0, 1));
        assert_eq!(days(When::Tomorrow, 15, 0), (1, 2));
        assert_eq!(days(When::Week, 15, 0), (0, 7));
        // Eleven at night by UTC is Saturday in Berlin, and one in the morning is Thursday in New York.
        assert_eq!(days(When::Today, 23, 60), (1, 2));
        assert_eq!(days(When::Today, 1, -300), (-1, 0));
    }

    #[test]
    fn a_weekend_is_this_one_until_sunday_is_over() {
        for day in -4..=2 {
            assert_eq!(days(When::Weekend, day * 24 + 12, 0), (1, 3), "{day}");
        }
        assert_eq!(days(When::Weekend, 3 * 24, 0), (8, 10));
    }

    #[test]
    fn a_page_starts_where_the_last_one_said() {
        let last = After {
            score: 7,
            starts_at: FRIDAY,
            id: uuid::Uuid::from_u128(5),
        };
        assert_eq!(parse(&cursor(FRIDAY - 9, last)), Some((FRIDAY - 9, last)));
        for no in ["", "1.2.3", "1.2.3.x", "-1.2.3.4", "1.99999999999.3.4"] {
            assert_eq!(parse(no), None, "{no}");
        }
    }
}
