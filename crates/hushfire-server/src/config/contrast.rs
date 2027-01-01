//! Whether an instance's colours can be read ([ADR 0005](../../../../docs/adr/0005-accessibility.md)).
//!
//! The rules are those of `packages/ui/src/contrast.ts`, as far as an instance can break them: the colours it can
//! change, against the app's own that it can't. `hearthlight.json` has the app's, and a test in the web app
//! keeps it the same as the app's tokens. Fixtures in `fixtures/instance/invalid` keep the two refusing alike.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use super::brand::{Theme, ThemeToken};

/// The app's own colours, by token.
type Colours = BTreeMap<String, String>;

#[derive(Debug, Deserialize)]
struct Hearthlight {
    night: Colours,
    day: Colours,
}

static HEARTHLIGHT: LazyLock<Hearthlight> = LazyLock::new(|| {
    serde_json::from_str(include_str!("hearthlight.json")).unwrap_or(Hearthlight {
        night: Colours::new(),
        day: Colours::new(),
    })
});

/// The colour behind the app at night, which is behind it while it opens.
pub(crate) fn background() -> &'static str {
    HEARTHLIGHT
        .night
        .get("bg")
        .map_or("#000000", String::as_str)
}

const GROUNDS: [&str; 3] = ["bg", "surface", "surface-raised"];

/// Each colour an instance can change, what it's seen on, and the least contrast between them.
const RULES: [(ThemeToken, &[&str], f64); 4] = [
    (ThemeToken::Ember, &GROUNDS, 4.5),
    (ThemeToken::Smoke, &GROUNDS, 4.5),
    (ThemeToken::OnEmber, &["ember-fill"], 4.5),
    (ThemeToken::EmberMark, &["bg"], 3.0),
];

/// The first pair that's too hard to read: which theme and colour, and what's wrong.
pub(super) fn unreadable(theme: &Theme) -> Option<(String, String)> {
    [
        ("night", &theme.night, &HEARTHLIGHT.night),
        ("day", &theme.day, &HEARTHLIGHT.day),
    ]
    .into_iter()
    .find_map(|(id, own, usual)| {
        let colour = |token: &str| {
            own.iter()
                .find(|(changed, _)| changed.name() == token)
                .map(|(_, value)| value)
                .or_else(|| usual.get(token))
                .and_then(|value| luminance(value))
        };
        RULES.iter().find_map(|(token, grounds, least)| {
            let token = token.name();
            grounds.iter().find_map(|ground| {
                let is = ratio(colour(token)?, colour(ground)?);
                (is < *least).then(|| {
                    let field = format!("theme.{id}.{token}");
                    (
                        field,
                        format!("is {is:.2}:1 on {ground}, and needs {least}:1 to be read"),
                    )
                })
            })
        })
    })
}

/// WCAG's contrast ratio between two luminances, from 1 to 21.
fn ratio(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// WCAG's relative luminance of a `#RGB` or `#RRGGBB` colour.
fn luminance(value: &str) -> Option<f64> {
    let digits: Vec<u32> = value
        .strip_prefix('#')?
        .chars()
        .map(|c| c.to_digit(16))
        .collect::<Option<_>>()?;
    let channels: [u32; 3] = match digits.len() {
        3 => [0, 1, 2].map(|at| digits[at] * 17),
        6 => [0, 2, 4].map(|at| digits[at] * 16 + digits[at + 1]),
        _ => return None,
    };
    let [red, green, blue] = channels.map(|channel| {
        let share = f64::from(channel) / 255.0;
        if share <= 0.03928 {
            share / 12.92
        } else {
            ((share + 0.055) / 1.055).powf(2.4)
        }
    });
    Some(0.2126 * red + 0.7152 * green + 0.0722 * blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_is_as_wcag_has_it() {
        let of = |a, b| ratio(luminance(a).unwrap(), luminance(b).unwrap());
        assert!((of("#000", "#ffffff") - 21.0).abs() < 1e-9);
        // The lightest grey that text can be on white.
        assert!(of("#767676", "#fff") > 4.5 && of("#777777", "#fff") < 4.5);
    }

    #[test]
    fn the_apps_own_colours_can_be_read_and_one_that_cant_is_named() {
        assert_eq!(unreadable(&Theme::default()), None);
        let mut theme = Theme::default();
        theme.day.insert(ThemeToken::Ember, "#FFE0B0".to_owned());
        let (field, reason) = unreadable(&theme).unwrap();
        assert_eq!(field, "theme.day.ember");
        assert!(reason.contains("needs 4.5:1"), "{reason}");
    }
}
