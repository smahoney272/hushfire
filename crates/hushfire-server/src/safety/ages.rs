//! Ages and audiences ([safety.md section 2](../../../../docs/design/safety.md#2-ages-and-audiences)).
//!
//! Someone gives a month and year of birth, and it's worked out which [`AgeBand`] they're in. A
//! guest's month and year are never kept, and nobody's are ever logged. Whether a band may be
//! somewhere is for [`super::Policy`] to say, so [`Audience::admits`] and [`MinimumAge::admits`]
//! can't be asked from outside this module.
//!
//! Nobody under 13 is let in anywhere, which [`MinimumAge`] can't express.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use hushfire_board::check::Rating;
use serde::{Deserialize, Serialize};

/// The oldest age anyone is taken to be. An earlier year is a mistake.
const OLDEST: u16 = 120;

/// A month and year of birth, as given on the age screen. It has no `Debug`, so it can't be
/// logged by accident.
#[expect(
    missing_debug_implementations,
    reason = "someone's month and year of birth must not reach the server's logs"
)]
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Born {
    /// The year, such as 2001.
    pub year: u16,
    /// The month, from 1 for January to 12.
    pub month: u8,
}

/// A calendar month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month {
    /// The year.
    pub year: u16,
    /// From 1 for January to 12.
    pub month: u8,
}

impl Month {
    /// This month, in UTC, by the server's clock.
    #[must_use]
    pub fn now() -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        Self::at(since.map_or(0, |d| d.as_secs()))
    }

    /// The month a time falls in, in seconds since 1970 in UTC.
    #[must_use]
    pub fn at(seconds: u64) -> Self {
        // Howard Hinnant's `civil_from_days`, counting from 1 March so leap days come last.
        let days = seconds / 86_400 + 719_468;
        let era = days / 146_097;
        let day_of_era = days % 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let from_march = (5 * day_of_year + 2) / 153;
        let month = if from_march < 10 {
            from_march + 3
        } else {
            from_march - 9
        };
        let year = year_of_era + era * 400 + u64::from(month <= 2);
        Self {
            year: u16::try_from(year).unwrap_or(u16::MAX),
            month: u8::try_from(month).unwrap_or(12),
        }
    }
}

/// How old someone is, roughly. Only the band is ever used or kept.
///
/// There's no band for under 13: nobody that young is let in (safety.md section 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgeBand {
    /// 13, 14 or 15.
    From13To15,
    /// 16 or 17.
    From16To17,
    /// 18 or over.
    Adult,
}

impl AgeBand {
    /// Every band, youngest first.
    pub const ALL: [Self; 3] = [Self::From13To15, Self::From16To17, Self::Adult];

    /// Works out the band of someone born in `born`, as of `today`.
    ///
    /// Only the month is known, so in the month of their birthday it counts as still to come. That
    /// takes nobody to be older than they are.
    ///
    /// # Errors
    ///
    /// Returns [`AgeError::BadDate`] if there's no such month, or it hasn't happened yet, or it
    /// was more than 120 years ago; and [`AgeError::Under13`] for someone under 13.
    pub fn of(born: Born, today: Month) -> Result<Self, AgeError> {
        let Born { year, month } = born;
        let given = Month { year, month };
        if !(1..=12).contains(&month) || given > today || today.year - year > OLDEST {
            return Err(AgeError::BadDate);
        }
        let age = (today.year - year).saturating_sub(u16::from(today.month <= month));
        match age {
            0..13 => Err(AgeError::Under13),
            13..16 => Ok(Self::From13To15),
            16..18 => Ok(Self::From16To17),
            _ => Ok(Self::Adult),
        }
    }

    /// The latest month anyone who has reached this band can have been born in, as of `today`: the
    /// same rule as [`AgeBand::of`], for asking the database who has moved up.
    #[must_use]
    pub fn latest_birth(self, today: Month) -> Month {
        let youngest = match self {
            Self::From13To15 => 13,
            Self::From16To17 => 16,
            Self::Adult => 18,
        };
        // The month before this one, that many years ago, since a birthday this month is still to
        // come.
        let (year, month) = if today.month <= 1 {
            (today.year.saturating_sub(1), 12)
        } else {
            (today.year, today.month - 1)
        };
        Month {
            year: year.saturating_sub(youngest),
            month,
        }
    }

    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::From13To15 => "13-15",
            Self::From16To17 => "16-17",
            Self::Adult => "18+",
        }
    }

    /// Reads a stored band.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        let found = Self::ALL.into_iter().find(|b| b.as_str() == stored);
        found.ok_or_else(|| UnknownValue(stored.to_owned()))
    }
}

/// A rough country, as an ISO 3166-1 alpha-2 code such as `GB`. It's one of the facts a safety
/// decision is made from (safety.md section 3), and `None` leaves it to the instance's default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "string"))]
#[serde(try_from = "String", into = "String")]
pub struct Country([u8; 2]);

impl TryFrom<String> for Country {
    type Error = UnknownValue;

    fn try_from(code: String) -> Result<Self, UnknownValue> {
        Self::parse(&code)
    }
}

impl From<Country> for String {
    fn from(country: Country) -> Self {
        country.as_str().to_owned()
    }
}

impl Country {
    /// As it's stored.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Always two ASCII letters, so this never falls back.
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// Reads a code of two capital letters.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(code: &str) -> Result<Self, UnknownValue> {
        match *code.as_bytes() {
            [a, b] if a.is_ascii_uppercase() && b.is_ascii_uppercase() => Ok(Self([a, b])),
            _ => Err(UnknownValue(code.to_owned())),
        }
    }
}

/// Why an age wasn't accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AgeError {
    /// There's no such month, or it hasn't happened yet, or it was too long ago.
    #[error("that isn't a month and year of birth")]
    BadDate,
    /// Under 13.
    #[error("too young for any room")]
    Under13,
}

/// How someone's age came to be known. Stronger checks are added here later, without changing
/// what's stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeGiven {
    /// They said it on the age screen.
    Declared,
}

impl AgeGiven {
    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Declared => "declared",
        }
    }

    /// Reads a stored value.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        match stored {
            "declared" => Ok(Self::Declared),
            _ => Err(UnknownValue(stored.to_owned())),
        }
    }
}

/// What's known about someone's age, and all that's kept of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Age {
    /// Their band.
    pub band: AgeBand,
    /// How it came to be known.
    pub given: AgeGiven,
}

impl Age {
    /// The younger of two ages someone has given, or this one if they're the same.
    #[must_use]
    pub fn younger(self, other: Self) -> Self {
        if other.band < self.band { other } else { self }
    }

    /// What someone said on the age screen.
    ///
    /// # Errors
    ///
    /// As [`AgeBand::of`].
    pub fn declared(born: Born, today: Month) -> Result<Self, AgeError> {
        let band = AgeBand::of(born, today)?;
        Ok(Self {
            band,
            given: AgeGiven::Declared,
        })
    }
}

/// A stored value this build doesn't know.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown stored value `{0}`")]
pub struct UnknownValue(pub String);

/// Who a room is for. Every room has one, chosen when it's opened, and it never changes, so
/// nobody is ever sent out of a room in a way that would show their age.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Audience {
    /// 13 and over.
    Mixed,
    /// 18 and over.
    AdultsOnly,
    /// 13 to 17, with the adults who run it. Only for spaces, once the instance has filled in the
    /// safeguarding checklist (ADR 0062).
    TeensOnly,
}

impl Audience {
    /// Whether someone in a band may be in a room for this audience.
    pub(super) const fn admits(self, band: AgeBand) -> bool {
        match self {
            Self::Mixed => true,
            Self::AdultsOnly => matches!(band, AgeBand::Adult),
            Self::TeensOnly => !matches!(band, AgeBand::Adult),
        }
    }

    /// Whether a room for this audience can play a game with this rating
    /// ([ADR 0100](../../../../docs/adr/0100-installing-packs.md)).
    #[must_use]
    pub const fn suits(self, rating: Rating) -> bool {
        match rating {
            Rating::Everyone | Rating::Teen => true,
            Rating::Adult => matches!(self, Self::AdultsOnly),
        }
    }

    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mixed => "mixed",
            Self::AdultsOnly => "adults-only",
            Self::TeensOnly => "teens-only",
        }
    }

    /// Reads a stored value.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        let all = [Self::Mixed, Self::AdultsOnly, Self::TeensOnly];
        let found = all.into_iter().find(|a| a.as_str() == stored);
        found.ok_or_else(|| UnknownValue(stored.to_owned()))
    }
}

/// The youngest anyone can be to play on an instance. It can't go below 13, and it goes up only at
/// the edge of a band, since only bands are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "13 | 16 | 18"))]
#[serde(try_from = "u8", into = "u8")]
pub enum MinimumAge {
    /// 13, Hushfire's default.
    #[default]
    Thirteen,
    /// 16, where that's the age of digital consent.
    Sixteen,
    /// 18, for an instance for adults.
    Eighteen,
}

impl MinimumAge {
    /// Whether someone in a band is old enough.
    pub(super) fn admits(self, band: AgeBand) -> bool {
        let youngest = match self {
            Self::Thirteen => AgeBand::From13To15,
            Self::Sixteen => AgeBand::From16To17,
            Self::Eighteen => AgeBand::Adult,
        };
        band >= youngest
    }
}

impl From<MinimumAge> for u8 {
    fn from(age: MinimumAge) -> Self {
        match age {
            MinimumAge::Thirteen => 13,
            MinimumAge::Sixteen => 16,
            MinimumAge::Eighteen => 18,
        }
    }
}

/// The age isn't one an instance can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} isn't a minimum age: use 13, 16 or 18. Nobody under 13 can play")]
pub struct NotAMinimumAge(u8);

impl TryFrom<u8> for MinimumAge {
    type Error = NotAMinimumAge;

    fn try_from(age: u8) -> Result<Self, Self::Error> {
        match age {
            13 => Ok(Self::Thirteen),
            16 => Ok(Self::Sixteen),
            18 => Ok(Self::Eighteen),
            _ => Err(NotAMinimumAge(age)),
        }
    }
}

impl fmt::Display for MinimumAge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", u8::from(*self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn born(year: u16, month: u8) -> Born {
        Born { year, month }
    }

    const MAY_2027: Month = Month {
        year: 2027,
        month: 5,
    };

    #[test]
    fn months_follow_the_calendar() {
        for (seconds, year, month) in [
            (0, 1970, 1),
            (951_782_399, 2000, 2),
            (951_782_400, 2000, 2),
            (951_868_800, 2000, 3),
            (1_798_761_599, 2026, 12),
            (1_798_761_600, 2027, 1),
            (4_107_542_400, 2100, 3),
        ] {
            assert_eq!(Month::at(seconds), Month { year, month }, "{seconds}");
        }
        assert!(Month::now().year >= 2026);
    }

    #[test]
    fn a_band_rolls_over_after_the_month_of_the_birthday() {
        for (given, band) in [
            (born(2014, 4), Ok(AgeBand::From13To15)),
            (born(2014, 5), Err(AgeError::Under13)),
            (born(2014, 6), Err(AgeError::Under13)),
            (born(2014, 3), Ok(AgeBand::From13To15)),
            (born(2013, 5), Ok(AgeBand::From13To15)),
            (born(2011, 4), Ok(AgeBand::From16To17)),
            (born(2011, 5), Ok(AgeBand::From13To15)),
            (born(2009, 4), Ok(AgeBand::Adult)),
            (born(2009, 5), Ok(AgeBand::From16To17)),
            (born(2027, 5), Err(AgeError::Under13)),
            (born(1907, 6), Ok(AgeBand::Adult)),
        ] {
            assert_eq!(
                AgeBand::of(given, MAY_2027),
                band,
                "{}-{}",
                given.year,
                given.month
            );
        }
    }

    #[test]
    fn everyone_born_by_a_bands_latest_month_is_in_it_or_older() {
        for today in (1..=12).map(|month| Month { year: 2027, month }) {
            for months in 0..12 * 25 {
                let count = 2027 * 12 + u16::from(today.month) - 1 - months;
                let given = born(count / 12, u8::try_from(count % 12).unwrap() + 1);
                let month = Month {
                    year: given.year,
                    month: given.month,
                };
                for band in AgeBand::ALL {
                    let reached = AgeBand::of(given, today).is_ok_and(|b| b >= band);
                    assert_eq!(
                        month <= band.latest_birth(today),
                        reached,
                        "{month:?} {band:?} {today:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_country_is_two_capital_letters() {
        assert_eq!(Country::parse("GB").unwrap().as_str(), "GB");
        for bad in ["", "G", "gb", "GBR", "G1", "é"] {
            assert!(Country::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn dates_that_cant_be_a_birth_are_refused() {
        for given in [
            born(2001, 0),
            born(2001, 13),
            born(2027, 6),
            born(2028, 1),
            born(1906, 12),
            born(0, 1),
        ] {
            assert_eq!(AgeBand::of(given, MAY_2027), Err(AgeError::BadDate));
        }
    }

    #[test]
    fn bands_ages_and_audiences_read_back_as_stored() {
        for band in AgeBand::ALL {
            assert_eq!(AgeBand::parse(band.as_str()), Ok(band));
        }
        for audience in [Audience::Mixed, Audience::AdultsOnly, Audience::TeensOnly] {
            assert_eq!(Audience::parse(audience.as_str()), Ok(audience));
            let json = serde_json::to_value(audience).unwrap();
            assert_eq!(json, serde_json::Value::from(audience.as_str()));
        }
        assert_eq!(AgeGiven::parse("declared"), Ok(AgeGiven::Declared));
        for unknown in ["12-", "adult", ""] {
            assert!(AgeBand::parse(unknown).is_err());
            assert!(Audience::parse(unknown).is_err());
            assert!(AgeGiven::parse(unknown).is_err());
        }
    }

    #[test]
    fn audiences_admit_their_bands() {
        use AgeBand::{Adult, From13To15, From16To17};
        let cases = [
            (Audience::Mixed, [true, true, true]),
            (Audience::AdultsOnly, [false, false, true]),
            (Audience::TeensOnly, [true, true, false]),
        ];
        for (audience, admitted) in cases {
            let bands = [From13To15, From16To17, Adult];
            for (band, yes) in bands.into_iter().zip(admitted) {
                assert_eq!(audience.admits(band), yes, "{audience:?} {band:?}");
            }
        }
    }

    #[test]
    fn the_minimum_age_is_13_16_or_18() {
        for (age, minimum) in [
            (13, MinimumAge::Thirteen),
            (16, MinimumAge::Sixteen),
            (18, MinimumAge::Eighteen),
        ] {
            assert_eq!(MinimumAge::try_from(age), Ok(minimum));
            assert_eq!(u8::from(minimum), age);
        }
        for age in [0, 12, 14, 15, 17, 21] {
            assert!(MinimumAge::try_from(age).is_err(), "{age}");
        }
        assert_eq!(MinimumAge::default(), MinimumAge::Thirteen);
        assert!(!MinimumAge::Sixteen.admits(AgeBand::From13To15));
        assert!(MinimumAge::Sixteen.admits(AgeBand::From16To17));
        assert!(!MinimumAge::Eighteen.admits(AgeBand::From16To17));
    }
}
