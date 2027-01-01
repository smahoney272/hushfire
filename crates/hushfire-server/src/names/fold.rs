//! Undoing what's done to a word to get it past a check: letters from other alphabets that look the
//! same, digits and signs that stand for letters, repeats, accents, and spaces between the letters.
//!
//! It finds whole words only. "Scunthorpe" holds a word that's on a list, and isn't one.

use unicode_normalization::UnicodeNormalization;

/// The Latin letter a character passes for, if it isn't Latin already.
const fn lookalike(c: char) -> Option<char> {
    Some(match c {
        // Cyrillic, Greek and Armenian capitals, and Latin letters NFKC leaves alone.
        'А' | 'Α' | 'ᴀ' => 'A',
        'В' | 'Β' | 'ʙ' => 'B',
        'С' | 'Ϲ' | 'ᴄ' => 'C',
        'ᴅ' | 'Đ' => 'D',
        'Е' | 'Ε' | 'ᴇ' => 'E',
        'ꜰ' => 'F',
        'Ԍ' | 'ɢ' => 'G',
        'Н' | 'Η' | 'ʜ' => 'H',
        'І' | 'Ι' | 'Ӏ' | 'ɪ' => 'I',
        'Ј' | 'ᴊ' => 'J',
        'К' | 'Κ' | 'ᴋ' => 'K',
        'Ł' | 'ʟ' => 'L',
        'М' | 'Μ' | 'ᴍ' => 'M',
        'Ν' | 'ɴ' => 'N',
        'О' | 'Ο' | 'Օ' | 'Ø' | 'ᴏ' => 'O',
        'Р' | 'Ρ' | 'ᴘ' => 'P',
        'Ԛ' => 'Q',
        'ʀ' => 'R',
        'Ѕ' | 'Տ' | 'ꜱ' => 'S',
        'Т' | 'Τ' | 'ᴛ' => 'T',
        'Ս' | 'ᴜ' => 'U',
        'Ѵ' | 'ᴠ' => 'V',
        'Ԝ' | 'ᴡ' => 'W',
        'Х' | 'Χ' => 'X',
        'У' | 'Υ' | 'ʏ' => 'Y',
        'Ζ' | 'ᴢ' => 'Z',
        // Small ones.
        'а' | 'α' | 'ɑ' => 'a',
        'в' | 'β' => 'b',
        'с' | 'ϲ' => 'c',
        'ԁ' | 'đ' => 'd',
        'е' | 'ε' | 'ɛ' => 'e',
        'ƒ' => 'f',
        'ɡ' | 'ց' => 'g',
        'һ' | 'հ' => 'h',
        'і' | 'ι' | 'ı' => 'i',
        'ј' => 'j',
        'к' | 'κ' => 'k',
        'ӏ' | 'ł' => 'l',
        'м' => 'm',
        'п' | 'η' | 'ո' => 'n',
        'о' | 'ο' | 'օ' | 'ø' => 'o',
        'р' | 'ρ' => 'p',
        'ԛ' => 'q',
        'г' => 'r',
        'ѕ' => 's',
        'т' | 'τ' => 't',
        'υ' | 'ս' => 'u',
        'ѵ' | 'ν' => 'v',
        'ԝ' | 'ω' => 'w',
        'х' | 'χ' => 'x',
        'у' | 'γ' => 'y',
        _ => return None,
    })
}

/// A letter in a circle, a square or a flag's half as the plain one. NFKC does most of the rest.
fn boxed(c: char) -> Option<char> {
    let starts = ['\u{1F150}', '\u{1F170}', '\u{1F1E6}'];
    starts.into_iter().find_map(|start| {
        let at = u32::from(c).checked_sub(u32::from(start))?;
        let at = u8::try_from(at).ok().filter(|at| *at < 26)?;
        Some(char::from(b'A' + at))
    })
}

fn plain(c: char) -> char {
    lookalike(c).or_else(|| boxed(c)).unwrap_or(c)
}

/// Text as someone skimming it reads it, for telling whether two are the same. Accents stay: Zoe
/// and Zoë are two people.
#[must_use]
pub fn key(text: &str) -> String {
    // Variation selectors pick how the character before them is drawn, and most do nothing.
    let seen = text
        .nfkc()
        .filter(|c| !matches!(c, '\u{FE00}'..='\u{FE0F}'))
        .map(plain);
    seen.collect::<String>().to_lowercase()
}

/// Text as it's drawn, where a capital I, a small L and a 1 are one shape. Unlike [`key`], capitals
/// count: "Ian" looks like "lan", and not like "Lan".
fn drawn(text: &str) -> String {
    let seen = text
        .nfkc()
        .filter(|c| !matches!(c, '\u{FE00}'..='\u{FE0F}'))
        .map(|c| match plain(c) {
            'I' | '1' | '|' => 'l',
            '0' => 'O',
            c => c,
        });
    seen.collect()
}

/// Whether two names would look the same to someone reading them.
#[must_use]
pub fn same(a: &str, b: &str) -> bool {
    key(a) == key(b) || drawn(a) == drawn(b)
}

/// Whether a name could be mistaken for another, by spaces and marks as well as by its letters.
#[must_use]
pub fn passes_for(name: &str, other: &str) -> bool {
    let bare = |text: &str| {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    same(name, other)
        || same(&bare(&key(name)), &bare(&key(other)))
        || drawn(&bare(name)) == drawn(&bare(other))
}

/// A character of a word, and the letters it could stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Glyph {
    /// As it is, in small letters.
    itself: char,
    /// What a digit or a sign could stand for. Empty for a letter.
    stands_for: &'static [char],
    /// Whether it was a capital.
    capital: bool,
}

impl Glyph {
    fn could_be(self, c: char) -> bool {
        self.itself == c || self.stands_for.contains(&c)
    }

    fn is_letter(self) -> bool {
        self.itself.is_alphabetic()
    }
}

/// The letters a digit or a sign is used for.
const fn stands_for(c: char) -> &'static [char] {
    match c {
        '0' => &['o'],
        '1' | '!' | '|' => &['i', 'l'],
        '3' | '€' => &['e'],
        '4' | '@' => &['a'],
        '5' | '$' => &['s'],
        '6' | '9' => &['g'],
        '7' | '+' => &['t'],
        '8' => &['b'],
        _ => &[],
    }
}

/// A text's characters as words are matched by. NFKD parts accents from their letters, and those that
/// go over any letter are dropped. Marks that are letters in their own right, as in Hindi, aren't
/// among them.
fn characters(text: &str) -> impl Iterator<Item = char> {
    text.nfkd()
        .filter(|c| !matches!(c, '\u{300}'..='\u{36F}'))
        .map(plain)
}

/// A listed word in the form [`Reading::has`] takes.
#[must_use]
pub fn listed(word: &str) -> String {
    characters(word).collect::<String>().to_lowercase()
}

type Word = Vec<Glyph>;

/// The words in a text, with signs such as `$` either as letters or as the ends of words.
fn split(text: &str, signs: bool) -> Vec<Word> {
    let mut words = vec![Word::new()];
    for c in characters(text) {
        let stands_for = stands_for(c);
        if c.is_alphanumeric() || (signs && !stands_for.is_empty()) {
            let small = c.to_lowercase().next().unwrap_or(c);
            let glyph = Glyph {
                itself: small,
                stands_for,
                capital: c.is_uppercase(),
            };
            if let Some(word) = words.last_mut() {
                word.push(glyph);
            }
        } else if !c.is_alphanumeric() && words.last().is_some_and(|w| !w.is_empty()) {
            words.push(Word::new());
        }
    }
    words.retain(|w| !w.is_empty());
    words
}

/// The parts of a word written like `BigBadWolf`.
fn humps(word: &[Glyph]) -> Vec<&[Glyph]> {
    word.chunk_by(|a, b| a.capital || !b.capital).collect()
}

/// A word without the digits around it, or a mark after it.
fn trimmed(word: &[Glyph]) -> &[Glyph] {
    let from = word.iter().position(|g| g.is_letter()).unwrap_or(0);
    let to = word.iter().rposition(|g| g.is_letter());
    word.get(from..=to.unwrap_or(0)).unwrap_or(word)
}

/// Every way to read the words of a text, for looking each up in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading(Vec<Word>);

impl Reading {
    /// Reads a text.
    #[must_use]
    pub fn of(text: &str) -> Self {
        let mut words = Vec::new();
        for signs in [false, true] {
            let found = split(text, signs);
            // Single letters in a row are one word, spaced out.
            for run in found.chunk_by(|a, b| a.len() == 1 && b.len() == 1) {
                if run.len() > 2 {
                    words.push(run.concat());
                }
            }
            for word in found {
                words.extend(humps(&word).into_iter().map(|w| trimmed(w).to_vec()));
                words.push(trimmed(&word).to_vec());
                words.push(word);
            }
        }
        words.sort_by_key(|w| w.iter().map(|g| g.itself).collect::<String>());
        words.dedup();
        Self(words)
    }

    /// Whether `listed` is one of the words, or its plural is.
    #[must_use]
    pub fn has(&self, listed: &str) -> bool {
        let entry: Vec<char> = listed.chars().collect();
        self.0.iter().any(|word| {
            is(word, &entry)
                || ['s', 'z'].into_iter().any(|end| {
                    let plural: Vec<char> = entry.iter().copied().chain([end]).collect();
                    is(word, &plural)
                })
        })
    }
}

/// Whether a word is the one listed, however it's disguised.
fn is(word: &[Glyph], listed: &[char]) -> bool {
    // A number isn't a word in disguise, and a 1 at the end is only a number: "Ana1" is Ana.
    let digits = listed.iter().all(char::is_ascii_digit);
    if !digits
        && (!word.iter().any(|g| g.is_letter()) || word.last().is_some_and(|g| g.itself == '1'))
    {
        return false;
    }
    spells(word, listed)
}

/// Whether the glyphs spell the letters. Three or more of a letter in a row are as many as it takes,
/// but two are two: "Niger" is a country.
fn spells(word: &[Glyph], listed: &[char]) -> bool {
    let Some(&letter) = listed.first() else {
        return word.is_empty();
    };
    let wanted = listed.iter().take_while(|c| **c == letter).count();
    let there = word.iter().take_while(|g| g.could_be(letter)).count();
    let rest = &listed[wanted..];
    (wanted..=there)
        .filter(|taken| *taken == wanted || *taken > 2)
        .any(|taken| spells(&word[taken..], rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, listed: &str) -> bool {
        Reading::of(text).has(listed)
    }

    // "Wolf" stands in for a listed word here, so the tests are easy to read.
    #[test]
    fn a_word_is_found_however_its_disguised() {
        for disguised in [
            "wolf",
            "WOLF",
            "Wolfs",
            "wolfz",
            "Big Wolf",
            "big_wolf",
            "wolf!",
            "BigWolf",
            "wolf99",
            "99wolf",
            "w0lf",
            "wo1f",
            "wo|f",
            "wo!f",
            "w.o.l.f",
            "w o l f",
            "w-0-l-f",
            "wooolf",
            "wwwoooolllffff",
            "wölf",
            "wólf",
            "ｗｏｌｆ",
            "𝔀𝓸𝓵𝓯",
            "ⓦⓞⓛⓕ",
            "🅆🄾🄻🄵",
            "🅦🅞🅛🅕",
            "🆆🅾🅻🅵",
            "ᴡᴏʟꜰ",
            "wоlf",
            "ԝοӏf",
            "xX wolf Xx",
        ] {
            assert!(found(disguised, "wolf"), "{disguised:?}");
        }
        assert!(found("$tar", "star"));
        assert!(found("st@r!", "star"));
        assert!(found("🇸🇹🇦🇷", "star"));
        assert!(found("1984", "1984"));
        assert!(found("born in 1984", "1984"));
    }

    #[test]
    fn a_word_inside_another_or_a_number_isnt_it() {
        for innocent in [
            "Wolfgang", "werewolf", "Woolf", "wol", "olf", "w olf", "Wo Lf", "8008", "",
        ] {
            assert!(!found(innocent, "wolf"), "{innocent:?}");
        }
        // Two of a letter aren't one, or one two.
        assert!(!found("bob", "boob"));
        assert!(!found("boob", "bob"));
        assert!(found("booob", "boob"));
        assert!(!found("Ana1", "anal"));
        assert!(found("ana1s", "anal"));
        assert!(!found("8008", "boob"));
        assert!(!found("19840", "1984"));
    }

    #[test]
    fn other_alphabets_are_read_as_themselves_too() {
        for word in ["волк", "йога", "λύκος", "élan"] {
            assert!(found(word, &listed(word)), "{word}");
        }
        assert!(!found("王伟", "wolf"));
        assert_eq!(key("Вера"), key("ВЕРА"));
    }

    #[test]
    fn names_that_look_the_same_are_the_same() {
        for (a, b) in [
            ("Ana", "ana"),
            ("Ana", "\u{FF21}na"),
            ("Ana", "Ana\u{FE0F}"),
            ("Ana", "Аnа"),
            ("Zoe\u{308}", "ZO\u{CB}"),
            ("Ian", "lan"),
            ("Al", "AI"),
            ("Oz", "0z"),
        ] {
            assert!(same(a, b), "{a:?} and {b:?}");
        }
        for (a, b) in [
            ("Ana", "Anna"),
            ("Ana", "Ana ✨"),
            ("Ian", "Lan"),
            ("Zoe", "Zoë"),
        ] {
            assert!(!same(a, b), "{a:?} and {b:?}");
        }
    }

    #[test]
    fn marks_and_spaces_dont_tell_a_name_from_another() {
        for close in ["Nia", "nia", "Nia.", "N i a", "~Nia~", "Nia ✨", "Nіa"] {
            assert!(passes_for(close, "Nia"), "{close:?}");
        }
        for other in ["Mia", "Nial", "Nia B", "✨"] {
            assert!(!passes_for(other, "Nia"), "{other:?}");
        }
    }
}
