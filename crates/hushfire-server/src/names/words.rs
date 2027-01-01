//! The word lists, one for each language ([ADR 0048](../../../../docs/adr/0048-name-and-text-checks.md)).
//!
//! **This file contains slurs and sexual words,** because it's what keeps them out of names.
//!
//! Before adding a word:
//!
//! - It's matched as a whole word, with its plural. Disguised spellings are found without listing
//!   them ([`fold`](super::fold)), so list only how it's spelled.
//! - A word that's also a first name, a surname, a place or an everyday word isn't blocked. Flag it
//!   if a moderator should look, or leave it out.
//! - Words people use for themselves, such as "queer" or "dyke", stay out of every list. A test
//!   holds that.

/// One language's lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// Its code, as configuration names it.
    pub code: &'static str,
    /// Never allowed: slurs, and words that exist to threaten or degrade.
    pub block: &'static [&'static str],
    /// Allowed, and shown to a moderator: innocent or not depending on what's meant.
    pub flag: &'static [&'static str],
    /// Sexual words and swearing: allowed, but for the strict rules.
    pub crude: &'static [&'static str],
    /// What the instance's own team is called, which nobody may call themself.
    pub team: &'static [&'static str],
    /// What the person running a game is called, which only they may call themself.
    pub narrator: &'static [&'static str],
}

/// Every language there's a list for.
pub const LANGUAGES: &[Language] = &[ENGLISH];

/// English.
pub const ENGLISH: Language = Language {
    code: "en",
    block: &[
        "beaner",
        "chinaman",
        "chinamen",
        "darkie",
        "fag",
        "faggot",
        "golliwog",
        "gook",
        "kike",
        "kys",
        "nigga",
        "nigger",
        "paedo",
        "paki",
        "pedo",
        "raghead",
        "rapist",
        "retard",
        "retarded",
        "shemale",
        "spic",
        "towelhead",
        "tranny",
        "trannies",
        "wetback",
    ],
    flag: &[
        "1488",
        "chink",
        "coon",
        "genocide",
        "groomer",
        "gypsy",
        "gypsies",
        "heil",
        "hitler",
        "holocaust",
        "incel",
        "jap",
        "lolita",
        "molester",
        "nazi",
        "negro",
        "negroes",
        "paedophile",
        "pedophile",
        "rape",
        "spastic",
        "suicide",
    ],
    crude: &[
        "anal",
        "arsehole",
        "asshole",
        "bastard",
        "bitch",
        "bitches",
        "blowjob",
        "bollocks",
        "boner",
        "boob",
        "bullshit",
        "clit",
        "cum",
        "cunt",
        "dickhead",
        "dildo",
        "fuck",
        "fucked",
        "fucker",
        "fucking",
        "handjob",
        "horny",
        "jizz",
        "milf",
        "motherfucker",
        "motherfucking",
        "nude",
        "orgasm",
        "penis",
        "penises",
        "piss",
        "porn",
        "pussy",
        "pussies",
        "sex",
        "sexy",
        "shit",
        "shitty",
        "slut",
        "tits",
        "titties",
        "twat",
        "vagina",
        "wank",
        "wanker",
        "whore",
    ],
    team: &[
        "admin",
        "administrator",
        "mod",
        "moderator",
        "operator",
        "staff",
    ],
    narrator: &["narrator"],
};
