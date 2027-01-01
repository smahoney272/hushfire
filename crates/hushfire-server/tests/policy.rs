//! The policy engine (ADR 0029): a table for each question, and properties that hold whatever the
//! settings are.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

use hushfire_server::safety::{
    Age, AgeBand, AgeGiven, Audience, Audiences, Capacity, Countries, Country, Decision,
    DirectMessages, Effective, FriendRequests, Game, Level, MinimumAge, MinorProfiles, NameRules,
    NotOffered, Other, Permit, Person, Photos, Policy, Preset, PrivateVoice, ProtectiveHold,
    Question, Refusal, Rule, Safer, SafetySettings, TeensOnlyStaff, Tie, Tightening, Video,
    VoiceWait,
};
use proptest::prelude::*;
use std::sync::Arc;

use AgeBand::{Adult, From13To15, From16To17};
use Decision::{Allow, Refuse};
use Tie::{Friends, ShareSpace, Strangers};

const PRIVATE: Decision = Refuse(Refusal::Private);
const INBOX: Decision = Decision::Safer(Safer::RequestInbox);
const TEXT: Decision = Decision::Safer(Safer::TextOnly);
const PLAIN: Decision = Decision::Safer(Safer::PlainText);

const fn no(rule: Rule, level: Level) -> Decision {
    Refuse(Refusal::Rule { rule, level })
}

const fn person(band: AgeBand) -> Person {
    Person::guest(Age {
        band,
        given: AgeGiven::Declared,
    })
}

const fn other(band: AgeBand, tie: Tie) -> Other {
    Other {
        band,
        tie,
        blocked: false,
        country: None,
    }
}

#[test]
fn a_block_keeps_two_people_out_of_the_same_room_and_nothing_else_does() {
    for band in AgeBand::ALL {
        for tie in [Strangers, ShareSpace, Friends] {
            let with = other(band, tie);
            let share = |with| flagship().decide(person(Adult), Question::ShareRoom { with });
            assert_eq!(share(with), Allow);
            let blocked = Other {
                blocked: true,
                ..with
            };
            assert_eq!(share(blocked), PRIVATE);
        }
    }
}

/// The rules an instance makes from the flagship's settings, changed by `change`.
fn policy(change: impl FnOnce(&mut SafetySettings)) -> Policy {
    let mut settings = SafetySettings::default();
    change(&mut settings);
    Policy::of(Effective::instance(settings), Audience::Mixed)
}

fn flagship() -> Policy {
    policy(|_| ())
}

fn audiences(offered: &[Audience]) -> Audiences {
    offered.iter().copied().collect()
}

#[test]
fn nobody_younger_than_the_instance_allows_has_an_account() {
    for (minimum, youngest) in [
        (MinimumAge::Thirteen, From13To15),
        (MinimumAge::Sixteen, From16To17),
        (MinimumAge::Eighteen, Adult),
    ] {
        let policy = policy(|s| s.minimum_age = minimum);
        for band in AgeBand::ALL {
            let expected = if band >= youngest {
                Allow
            } else {
                no(Rule::MinimumAge, Level::Instance)
            };
            let decided = policy.decide(person(band), Question::MakeAccount);
            assert_eq!(decided, expected, "{minimum} {band:?}");
        }
    }
}

#[test]
fn a_room_checks_the_instance_before_its_audience() {
    let at_16 = policy(|s| s.minimum_age = MinimumAge::Sixteen);
    let instance = no(Rule::MinimumAge, Level::Instance);
    let room = no(Rule::Audience, Level::Room);
    for (audience, band, expected) in [
        (Audience::Mixed, From13To15, instance),
        (Audience::AdultsOnly, From13To15, instance),
        (Audience::Mixed, From16To17, Allow),
        (Audience::AdultsOnly, From16To17, room),
        (Audience::AdultsOnly, Adult, Allow),
        (Audience::TeensOnly, From16To17, Allow),
        (Audience::TeensOnly, Adult, room),
    ] {
        let decided = at_16.decide(person(band), Question::EnterRoom { audience });
        assert_eq!(decided, expected, "{audience:?} {band:?}");
        assert_eq!(
            at_16.enter_room(person(band), audience).is_ok(),
            expected == Allow
        );
    }
}

#[test]
fn guest_rooms_take_an_offered_audience_and_never_teens_only() {
    let usual = flagship();
    assert_eq!(usual.guest_room(None), Ok(Audience::Mixed));
    assert_eq!(
        usual.guest_room(Some(Audience::AdultsOnly)),
        Ok(Audience::AdultsOnly)
    );
    assert_eq!(usual.guest_room(Some(Audience::TeensOnly)), Err(NotOffered));
    let adults = Policy::of(
        Effective::instance(Preset::AdultsOnly.settings()),
        Audience::AdultsOnly,
    );
    assert_eq!(adults.guest_room(None), Ok(Audience::AdultsOnly));
    assert_eq!(adults.guest_room(Some(Audience::Mixed)), Err(NotOffered));
    let teens = SafetySettings {
        audiences: audiences(&[Audience::Mixed, Audience::TeensOnly]),
        ..SafetySettings::default()
    };
    let unchecked = Policy::of(Effective::instance(teens), Audience::TeensOnly);
    assert_eq!(unchecked.guest_room(None), Err(NotOffered));
}

#[test]
fn a_new_account_waits_to_talk_aloud_only_in_listed_games() {
    let wait = no(Rule::VoiceWait, Level::Instance);
    for (account_hours, game, expected) in [
        (Some(24), Game::Listed, Allow),
        (Some(23), Game::Listed, wait),
        (None, Game::Listed, wait),
        (Some(0), Game::Invited, Allow),
        (None, Game::Invited, Allow),
    ] {
        let who = Person {
            account_hours,
            ..person(From13To15)
        };
        let decided = flagship().decide(who, Question::Speak { game });
        assert_eq!(decided, expected, "{account_hours:?} {game:?}");
    }
}

#[test]
fn cameras_follow_the_rooms_audience() {
    let refused = no(Rule::Video, Level::Instance);
    for (video, in_mixed, in_adults_only) in [
        (Video::Everywhere, Allow, Allow),
        (Video::AdultsOnlyRooms, refused, Allow),
        (Video::Off, refused, refused),
    ] {
        let policy = policy(|s| s.video = video);
        for (audience, expected) in [
            (Audience::Mixed, in_mixed),
            (Audience::AdultsOnly, in_adults_only),
        ] {
            let decided = policy.decide(person(Adult), Question::ShowVideo { audience });
            assert_eq!(decided, expected, "{video:?} {audience:?}");
        }
    }
}

#[test]
fn only_adults_are_ever_shown_photos_and_a_setting_says_where() {
    for (photos, in_mixed, in_adults_only) in [
        (Photos::Everywhere, true, true),
        (Photos::AdultsOnlyPlaces, false, true),
        (Photos::Off, false, false),
    ] {
        let policy = policy(|s| s.photos = photos);
        assert_eq!(policy.has_photos(), photos != Photos::Off);
        assert_eq!(policy.shows_photos(Adult, Audience::Mixed), in_mixed);
        assert_eq!(
            policy.shows_photos(Adult, Audience::AdultsOnly),
            in_adults_only
        );
        for band in [AgeBand::From13To15, AgeBand::From16To17] {
            for audience in [Audience::Mixed, Audience::AdultsOnly, Audience::TeensOnly] {
                assert!(!policy.shows_photos(band, audience), "{photos:?} {band:?}");
            }
        }
    }
}

#[test]
fn a_private_talk_between_a_minor_and_an_adult_is_in_writing() {
    for (voice, same_ages, across) in [
        (PrivateVoice::Everyone, Allow, Allow),
        (PrivateVoice::NotAcrossAges, Allow, TEXT),
        (PrivateVoice::Off, TEXT, TEXT),
    ] {
        let policy = policy(|s| s.private_voice = voice);
        for (one, two, expected) in [
            (Adult, Adult, same_ages),
            (From13To15, From16To17, same_ages),
            (From16To17, Adult, across),
            (Adult, From13To15, across),
        ] {
            let to = other(two, Strangers);
            let decided = policy.decide(person(one), Question::WhisperAloud { to });
            assert_eq!(decided, expected, "{voice:?} {one:?} {two:?}");
            let written = policy.decide(person(one), Question::Whisper { to });
            assert_eq!(written, Allow, "writing is always open");
        }
    }
}

#[test]
fn direct_messages_follow_the_setting_between_adults() {
    let refused = no(Rule::DirectMessages, Level::Instance);
    for (messages, strangers, share_space, friends) in [
        (DirectMessages::Everyone, INBOX, Allow, Allow),
        (DirectMessages::Members, refused, Allow, Allow),
        (DirectMessages::Friends, refused, refused, Allow),
        (DirectMessages::Off, refused, refused, refused),
    ] {
        let policy = policy(|s| s.direct_messages = messages);
        for (tie, expected) in [
            (Strangers, strangers),
            (ShareSpace, share_space),
            (Friends, friends),
        ] {
            let message = Question::Message {
                to: other(Adult, tie),
                capacity: Capacity::Themselves,
            };
            let decided = policy.decide(person(Adult), message);
            assert_eq!(decided, expected, "{messages:?} {tie:?}");
        }
    }
}

/// Who can be in touch outside games, with messages and friend requests open to everyone, so only
/// the protections for minors are left.
#[test]
fn minors_are_out_of_reach_of_adults_and_strangers() {
    use Permit::{Allowed, Off};
    for (adults, strangers, one, two, tie, reached) in [
        // The flagship's.
        (Off, Off, Adult, From13To15, Strangers, false),
        (Off, Off, Adult, From16To17, ShareSpace, false),
        (Off, Off, From16To17, Adult, Friends, false),
        (Off, Off, From13To15, From16To17, Strangers, false),
        (Off, Off, From13To15, From16To17, ShareSpace, true),
        (Off, Off, Adult, Adult, Strangers, true),
        // Each loosened alone.
        (Allowed, Off, Adult, From13To15, ShareSpace, true),
        (Allowed, Off, Adult, From13To15, Strangers, false),
        (Allowed, Off, From13To15, Adult, Strangers, false),
        (Off, Allowed, From13To15, From13To15, Strangers, true),
        (Off, Allowed, Adult, From13To15, Strangers, false),
        (Allowed, Allowed, Adult, From13To15, Strangers, true),
    ] {
        let policy = policy(|s| {
            s.direct_messages = DirectMessages::Everyone;
            s.friend_requests = FriendRequests::Everyone;
            s.minors_and_adults = adults;
            s.minors_and_strangers = strangers;
        });
        let whom = other(two, tie);
        let case = format!("{adults:?} {strangers:?} {one:?} {two:?} {tie:?}");
        let befriend = policy.decide(person(one), Question::Befriend { whom });
        assert_eq!(befriend, if reached { Allow } else { PRIVATE }, "{case}");
        let message = Question::Message {
            to: whom,
            capacity: Capacity::Themselves,
        };
        let expected = match (reached, tie) {
            (false, _) => PRIVATE,
            (true, Strangers) => INBOX,
            (true, _) => Allow,
        };
        assert_eq!(policy.decide(person(one), message), expected, "{case}");
    }
}

#[test]
fn a_moderator_can_reach_a_minor_as_one_but_not_past_a_block() {
    let strict = policy(|s| *s = Preset::StrictForMinors.settings());
    let to = other(From13To15, ShareSpace);
    let message = |to| Question::Message {
        to,
        capacity: Capacity::Moderator,
    };
    assert_eq!(strict.decide(person(Adult), message(to)), Allow);
    let blocked = Other {
        blocked: true,
        ..to
    };
    assert_eq!(strict.decide(person(Adult), message(blocked)), PRIVATE);
}

/// Messages and friend requests open to everyone, minors and adults included.
fn wide_open() -> Policy {
    policy(|s| {
        s.direct_messages = DirectMessages::Everyone;
        s.friend_requests = FriendRequests::Everyone;
        s.minors_and_adults = Permit::Allowed;
        s.minors_and_strangers = Permit::Allowed;
    })
}

#[test]
fn someone_on_a_protective_hold_can_reach_adults_but_no_minor() {
    let policy = wide_open();
    let held = Person {
        held: true,
        ..person(Adult)
    };
    for tie in [Strangers, ShareSpace, Friends] {
        for band in AgeBand::ALL {
            let whom = other(band, tie);
            let reached = band == Adult;
            for capacity in [Capacity::Themselves, Capacity::Moderator] {
                let message = Question::Message { to: whom, capacity };
                let usual = policy.decide(person(Adult), message);
                assert_ne!(usual, PRIVATE, "{band:?} {tie:?}");
                let expected = if reached { usual } else { PRIVATE };
                assert_eq!(policy.decide(held, message), expected, "{band:?} {tie:?}");
            }
            let befriend = policy.decide(held, Question::Befriend { whom });
            assert_eq!(befriend, if reached { Allow } else { PRIVATE });
            // They can still play, with anyone.
            let share = policy.decide(held, Question::ShareRoom { with: whom });
            assert_eq!(share, Allow);
            assert_eq!(policy.decide(held, Question::Whisper { to: whom }), Allow);
        }
    }
    let audience = Audience::Mixed;
    assert_eq!(policy.decide(held, Question::Play), Allow);
    assert_eq!(policy.decide(held, Question::EnterRoom { audience }), Allow);
}

#[test]
fn links_in_chat_minors_can_read_are_plain_text_unless_theyre_listed() {
    let loose = policy(|s| s.minor_links = Permit::Allowed);
    for (audience, listed, expected) in [
        (Audience::Mixed, false, PLAIN),
        (Audience::Mixed, true, Allow),
        (Audience::TeensOnly, false, PLAIN),
        (Audience::TeensOnly, true, Allow),
        (Audience::AdultsOnly, false, Allow),
        (Audience::AdultsOnly, true, Allow),
    ] {
        let post = Question::PostLink { audience, listed };
        // It's who can read it that counts, not who wrote it.
        for band in AgeBand::ALL {
            assert_eq!(flagship().decide(person(band), post), expected);
            assert_eq!(loose.decide(person(band), post), Allow);
        }
    }
}

#[test]
fn minors_cant_send_links_in_direct_messages() {
    let refused = no(Rule::MinorLinks, Level::Instance);
    let loose = policy(|s| s.minor_links = Permit::Allowed);
    for (one, two, expected, loosened) in [
        (From13To15, From13To15, refused, Allow),
        (From16To17, From13To15, refused, Allow),
        (From16To17, Adult, refused, PRIVATE),
        (Adult, Adult, Allow, Allow),
        // A link is a message too, so it reaches nobody a message couldn't.
        (Adult, From16To17, PRIVATE, PRIVATE),
    ] {
        let to = other(two, ShareSpace);
        let link = Question::MessageLink { to };
        assert_eq!(flagship().decide(person(one), link), expected);
        assert_eq!(loose.decide(person(one), link), loosened);
    }
}

#[test]
fn a_game_with_a_minor_seated_cant_be_broadcast() {
    let loose = policy(|s| s.minors_broadcast = Permit::Allowed);
    for youngest in AgeBand::ALL {
        let broadcast = Question::Broadcast { youngest };
        // An adult streaming it makes no difference, and nor does a minor.
        for band in AgeBand::ALL {
            let expected = if youngest == Adult { Allow } else { PRIVATE };
            assert_eq!(flagship().decide(person(band), broadcast), expected);
            assert_eq!(loose.decide(person(band), broadcast), Allow);
        }
    }
}

#[test]
fn a_minors_game_history_is_private_and_never_wider_than_their_profile() {
    let shown = policy(|s| s.minor_histories = Permit::Allowed);
    for (band, tie, usual, loosened) in [
        (Adult, Strangers, Allow, Allow),
        (From16To17, Friends, PRIVATE, Allow),
        (From13To15, ShareSpace, PRIVATE, Allow),
        (From13To15, Strangers, PRIVATE, PRIVATE),
    ] {
        let see = Question::SeeHistory {
            of: other(band, tie),
        };
        for asking in AgeBand::ALL {
            assert_eq!(flagship().decide(person(asking), see), usual);
            assert_eq!(shown.decide(person(asking), see), loosened);
        }
    }
}

#[test]
fn what_someone_does_is_for_those_who_may_be_in_touch() {
    let open = policy(|s| s.minors_and_adults = Permit::Allowed);
    for (asking, of, tie, usual, loosened) in [
        (Adult, Adult, Strangers, Allow, Allow),
        (Adult, From16To17, Friends, PRIVATE, Allow),
        (From16To17, Adult, ShareSpace, PRIVATE, Allow),
        (From13To15, From16To17, Friends, Allow, Allow),
        (From13To15, From16To17, Strangers, PRIVATE, PRIVATE),
    ] {
        let see = Question::SeeDoing { of: other(of, tie) };
        assert_eq!(flagship().decide(person(asking), see), usual);
        assert_eq!(open.decide(person(asking), see), loosened);
    }
}

#[test]
fn friend_requests_follow_the_setting() {
    let refused = no(Rule::FriendRequests, Level::Instance);
    for (requests, strangers, share_space) in [
        (FriendRequests::Everyone, Allow, Allow),
        (FriendRequests::Members, refused, Allow),
        (FriendRequests::Off, refused, refused),
    ] {
        let policy = policy(|s| s.friend_requests = requests);
        for (tie, expected) in [(Strangers, strangers), (ShareSpace, share_space)] {
            let whom = other(Adult, tie);
            let decided = policy.decide(person(Adult), Question::Befriend { whom });
            assert_eq!(decided, expected, "{requests:?} {tie:?}");
        }
    }
}

#[test]
fn minors_are_suggested_to_nobody_and_seen_only_by_who_they_know() {
    let loose = policy(|s| {
        s.minors_suggested = Permit::Allowed;
        s.minor_profiles = MinorProfiles::Everyone;
    });
    for (band, tie, suggested, seen) in [
        (Adult, Strangers, Allow, Allow),
        (From16To17, Strangers, PRIVATE, PRIVATE),
        (From16To17, ShareSpace, PRIVATE, Allow),
        (From13To15, Friends, PRIVATE, Allow),
    ] {
        let whom = other(band, tie);
        let ask = |policy: &Policy, question| policy.decide(person(From16To17), question);
        let suggest = Question::BeSuggested { whom };
        let see = Question::SeeProfile { of: whom };
        assert_eq!(ask(&flagship(), suggest), suggested, "{band:?} {tie:?}");
        assert_eq!(ask(&flagship(), see), seen, "{band:?} {tie:?}");
        assert_eq!(ask(&loose, suggest), Allow);
        assert_eq!(ask(&loose, see), Allow);
    }
}

#[test]
fn a_refusal_names_the_level_that_set_the_rule() {
    let space = Tightening {
        direct_messages: Some(DirectMessages::Friends),
        ..Tightening::default()
    };
    let group = Tightening {
        direct_messages: Some(DirectMessages::Members),
        friend_requests: Some(FriendRequests::Off),
        ..Tightening::default()
    };
    let settings = Effective::instance(SafetySettings::default())
        .tightened(&space, Level::Space)
        .tightened(&group, Level::Group);
    let policy = Policy::of(settings, Audience::Mixed);
    let whom = other(Adult, ShareSpace);
    let message = Question::Message {
        to: whom,
        capacity: Capacity::Themselves,
    };
    assert_eq!(
        policy.decide(person(Adult), message),
        no(Rule::DirectMessages, Level::Space)
    );
    assert_eq!(
        policy.decide(person(Adult), Question::Befriend { whom }),
        no(Rule::FriendRequests, Level::Group)
    );
}

fn any_audiences() -> impl Strategy<Value = Audiences> {
    let all = vec![Audience::Mixed, Audience::AdultsOnly, Audience::TeensOnly];
    proptest::sample::subsequence(all, 0..=3).prop_map(|offered| audiences(&offered))
}

fn permit() -> impl Strategy<Value = Permit> {
    prop_oneof![Just(Permit::Allowed), Just(Permit::Off)]
}

fn settings() -> impl Strategy<Value = SafetySettings> {
    let contact = (
        prop_oneof![
            Just(DirectMessages::Everyone),
            Just(DirectMessages::Members),
            Just(DirectMessages::Friends),
            Just(DirectMessages::Off)
        ],
        prop_oneof![
            Just(FriendRequests::Everyone),
            Just(FriendRequests::Members),
            Just(FriendRequests::Off)
        ],
        permit(),
        permit(),
        permit(),
        prop_oneof![Just(MinorProfiles::Everyone), Just(MinorProfiles::Members)],
    );
    let minors = (
        permit(),
        permit(),
        permit(),
        prop_oneof![Just(ProtectiveHold::Off), Just(ProtectiveHold::On)],
        prop_oneof![
            Just(TeensOnlyStaff::AnyAdult),
            Just(TeensOnlyStaff::Vetted),
            Just(TeensOnlyStaff::VettedTeam)
        ],
        permit(),
    );
    let games = (
        prop_oneof![
            Just(MinimumAge::Thirteen),
            Just(MinimumAge::Sixteen),
            Just(MinimumAge::Eighteen)
        ],
        any_audiences(),
        prop_oneof![
            Just(PrivateVoice::Everyone),
            Just(PrivateVoice::NotAcrossAges),
            Just(PrivateVoice::Off)
        ],
        (0u16..100).prop_map(VoiceWait),
        prop_oneof![
            Just(Video::Everywhere),
            Just(Video::AdultsOnlyRooms),
            Just(Video::Off)
        ],
        prop_oneof![Just(NameRules::Standard), Just(NameRules::Strict)],
        prop_oneof![
            Just(Photos::Everywhere),
            Just(Photos::AdultsOnlyPlaces),
            Just(Photos::Off)
        ],
    );
    (contact, minors, games).prop_map(|(contact, minors, games)| SafetySettings {
        minimum_age: games.0,
        audiences: games.1,
        direct_messages: contact.0,
        friend_requests: contact.1,
        minors_and_adults: contact.2,
        minors_and_strangers: contact.3,
        minors_suggested: contact.4,
        minor_profiles: contact.5,
        private_voice: games.2,
        voice_wait: games.3,
        video: games.4,
        names: games.5,
        photos: games.6,
        minor_links: minors.0,
        minor_paid: minors.5,
        minors_broadcast: minors.1,
        minor_histories: minors.2,
        protective_hold: minors.3,
        teens_only_staff: minors.4,
    })
}

/// What a space or group might ask for: any value of any setting, looser ones too.
fn tightening() -> impl Strategy<Value = Tightening> {
    (settings(), any::<u32>()).prop_map(|(s, asked)| {
        fn pick<T>(asked: u32, bit: u32, value: T) -> Option<T> {
            (asked & (1 << bit) != 0).then_some(value)
        }
        Tightening {
            minimum_age: pick(asked, 0, s.minimum_age),
            audiences: pick(asked, 1, s.audiences),
            direct_messages: pick(asked, 2, s.direct_messages),
            friend_requests: pick(asked, 3, s.friend_requests),
            minors_and_adults: pick(asked, 4, s.minors_and_adults),
            minors_and_strangers: pick(asked, 5, s.minors_and_strangers),
            minors_suggested: pick(asked, 6, s.minors_suggested),
            minor_profiles: pick(asked, 7, s.minor_profiles),
            private_voice: pick(asked, 8, s.private_voice),
            voice_wait: pick(asked, 9, s.voice_wait),
            video: pick(asked, 10, s.video),
            photos: pick(asked, 16, s.photos),
            names: pick(asked, 11, s.names),
            minor_links: pick(asked, 12, s.minor_links),
            minor_paid: pick(asked, 18, s.minor_paid),
            minors_broadcast: pick(asked, 13, s.minors_broadcast),
            minor_histories: pick(asked, 14, s.minor_histories),
            protective_hold: pick(asked, 15, s.protective_hold),
            teens_only_staff: pick(asked, 17, s.teens_only_staff),
        }
    })
}

#[test]
fn rooms_for_teens_only_always_have_the_strict_name_rules() {
    for names in [NameRules::Standard, NameRules::Strict] {
        let policy = policy(|s| s.names = names);
        assert_eq!(policy.name_rules(Audience::TeensOnly), NameRules::Strict);
        for audience in [Audience::Mixed, Audience::AdultsOnly] {
            assert_eq!(policy.name_rules(audience), names);
        }
    }
}

fn band() -> impl Strategy<Value = AgeBand> {
    prop_oneof![Just(From13To15), Just(From16To17), Just(Adult)]
}

fn someone() -> impl Strategy<Value = Person> {
    let hours = proptest::option::of(0u32..200);
    (band(), hours, any::<bool>()).prop_map(|(band, account_hours, held)| Person {
        account_hours,
        held,
        ..person(band)
    })
}

fn anyone_else() -> impl Strategy<Value = Other> {
    let tie = prop_oneof![Just(Strangers), Just(ShareSpace), Just(Friends)];
    (band(), tie, any::<bool>()).prop_map(|(band, tie, blocked)| Other {
        blocked,
        ..other(band, tie)
    })
}

/// Every question about two people.
fn about_two(who: Other) -> [Question; 12] {
    [
        Question::ShareRoom { with: who },
        Question::Hear { from: who },
        Question::Whisper { to: who },
        Question::WhisperAloud { to: who },
        Question::Message {
            to: who,
            capacity: Capacity::Themselves,
        },
        Question::Message {
            to: who,
            capacity: Capacity::Moderator,
        },
        Question::Befriend { whom: who },
        Question::BeSuggested { whom: who },
        Question::SeeProfile { of: who },
        Question::SeeHistory { of: who },
        Question::SeeDoing { of: who },
        Question::MessageLink { to: who },
    ]
}

/// Every question about one person.
fn about_one() -> Vec<Question> {
    let mut questions = vec![
        Question::MakeAccount,
        Question::Play,
        Question::Speak {
            game: Game::Invited,
        },
        Question::Speak { game: Game::Listed },
    ];
    for audience in [Audience::Mixed, Audience::AdultsOnly, Audience::TeensOnly] {
        questions.push(Question::EnterRoom { audience });
        questions.push(Question::ShowVideo { audience });
        for listed in [false, true] {
            questions.push(Question::PostLink { audience, listed });
        }
    }
    for youngest in AgeBand::ALL {
        questions.push(Question::Broadcast { youngest });
    }
    questions
}

/// How much a decision allows.
const fn openness(decision: Decision) -> u8 {
    match decision {
        Allow => 2,
        Decision::Safer(_) => 1,
        Refuse(_) => 0,
    }
}

/// What an operator might ask for one country's people.
fn for_a_country() -> impl Strategy<Value = Tightening> {
    tightening().prop_map(|asked| Tightening {
        audiences: None,
        photos: None,
        names: None,
        minor_links: None,
        minor_paid: None,
        protective_hold: None,
        teens_only_staff: None,
        ..asked
    })
}

fn country(code: &str) -> Country {
    Country::parse(code).unwrap()
}

/// The policy, and the same with this asked for the people from GB.
fn with_and_without(settings: SafetySettings, asked: Tightening) -> [Policy; 2] {
    let everywhere = Policy::of(Effective::instance(settings), Audience::Mixed);
    let countries = Countries::from([(country("GB"), asked)]);
    let stricter = everywhere.clone().with_countries(Arc::new(countries));
    [everywhere, stricter]
}

proptest! {
    /// Wherever either of two people is from, a country only ever makes things stricter, and changes nothing for people
    /// from elsewhere or from nobody knows where.
    #[test]
    fn a_country_only_makes_things_stricter_and_only_for_its_people(
        settings in settings(), asked in for_a_country(), who in someone(), whom in anyone_else(),
        mine in 0usize..3, theirs in 0usize..3,
    ) {
        prop_assert!(asked.is_about_people());
        let from = [None, Some(country("GB")), Some(country("SE"))];
        let who = Person { country: from[mine], ..who };
        let whom = Other { country: from[theirs], ..whom };
        let [everywhere, stricter] = with_and_without(settings, asked);
        for question in about_one().into_iter().chain(about_two(whom)) {
            let (before, after) = (everywhere.decide(who, question), stricter.decide(who, question));
            prop_assert!(openness(after) <= openness(before), "{:?}", question);
            if mine != 1 && theirs != 1 {
                prop_assert_eq!(after, before, "{:?}", question);
            }
            // Where the other person is from is theirs, so no rule is named for it.
            if mine != 1 && after != before {
                prop_assert!(!matches!(after, Refuse(Refusal::Rule { .. })), "{:?}", question);
            }
        }
    }

    /// Someone who's banned can do nothing with anyone else, whatever the settings, and is told
    /// it's a ban.
    #[test]
    fn no_setting_gets_past_a_ban(
        settings in settings(), who in someone(), whom in anyone_else(),
    ) {
        let policy = Policy::of(Effective::instance(settings), Audience::Mixed);
        let who = Person { banned: true, ..who };
        for question in about_one().into_iter().chain(about_two(whom)) {
            let decision = policy.decide(who, question);
            prop_assert_eq!(decision, no(Rule::Banned, Level::Instance), "{:?}", question);
        }
    }

    #[test]
    fn no_setting_gets_past_a_block(
        settings in settings(), who in someone(), whom in anyone_else(),
    ) {
        let policy = Policy::of(Effective::instance(settings), Audience::Mixed);
        let whom = Other { blocked: true, ..whom };
        for question in about_two(whom) {
            let decision = policy.decide(who, question);
            prop_assert_eq!(openness(decision), 0, "{:?}", question);
        }
    }

    /// Whatever the settings, someone being held for a report reaches no minor outside games.
    #[test]
    fn no_setting_gets_past_a_protective_hold(
        settings in settings(), who in someone(), whom in anyone_else(),
    ) {
        let policy = Policy::of(Effective::instance(settings), Audience::Mixed);
        let who = Person { held: true, ..who };
        prop_assume!(whom.band != Adult);
        for question in [
            Question::Message { to: whom, capacity: Capacity::Themselves },
            Question::Message { to: whom, capacity: Capacity::Moderator },
            Question::MessageLink { to: whom },
            Question::Befriend { whom },
        ] {
            let decision = policy.decide(who, question);
            prop_assert_eq!(openness(decision), 0, "{:?}", question);
        }
    }

    /// Someone who hears a rule named learns nothing about the other person: they'd hear the same
    /// of anybody they know as well, of any age, blocked or not.
    #[test]
    fn a_named_rule_says_nothing_about_the_other_person(
        settings in settings(), who in someone(), one in anyone_else(), two in anyone_else(),
    ) {
        let policy = Policy::of(Effective::instance(settings), Audience::Mixed);
        let two = Other { tie: one.tie, ..two };
        for (question, same) in about_two(one).into_iter().zip(about_two(two)) {
            let decision = policy.decide(who, question);
            if matches!(decision, Refuse(Refusal::Rule { .. })) {
                prop_assert_eq!(decision, policy.decide(who, same), "{:?}", question);
            }
        }
    }

    #[test]
    fn a_space_or_group_never_allows_more_than_its_instance(
        settings in settings(), space in tightening(), group in tightening(),
        who in someone(), whom in anyone_else(),
    ) {
        let instance = Effective::instance(settings);
        let in_space = instance.tightened(&space, Level::Space);
        let in_group = in_space.tightened(&group, Level::Group);
        let chain = [instance, in_space, in_group].map(|s| Policy::of(s, Audience::Mixed));
        for question in about_one().into_iter().chain(about_two(whom)) {
            let allowed = chain.each_ref().map(|p| openness(p.decide(who, question)));
            prop_assert!(allowed.is_sorted_by(|a, b| a >= b), "{:?} {:?}", question, allowed);
        }
        for audience in [Audience::Mixed, Audience::AdultsOnly, Audience::TeensOnly] {
            let offered = chain.each_ref().map(|p| p.guest_room(Some(audience)).is_ok());
            prop_assert!(offered.is_sorted_by(|a, b| a >= b), "{:?} {:?}", audience, offered);
        }
    }
}

#[test]
fn both_peoples_countries_count_and_only_ones_own_is_named() {
    let asked = Tightening {
        minimum_age: Some(MinimumAge::Sixteen),
        direct_messages: Some(DirectMessages::Friends),
        private_voice: Some(PrivateVoice::Off),
        ..Tightening::default()
    };
    let [_, policy] = with_and_without(SafetySettings::default(), asked);
    let gb = Some(country("GB"));
    let (here, there) = (
        Person {
            country: gb,
            ..person(Adult)
        },
        person(Adult),
    );
    let (them, us) = (
        other(Adult, ShareSpace),
        Other {
            country: gb,
            ..other(Adult, ShareSpace)
        },
    );
    let message = |to| Question::Message {
        to,
        capacity: Capacity::Themselves,
    };
    assert_eq!(policy.decide(there, message(them)), Allow);
    assert_eq!(
        policy.decide(here, message(them)),
        no(Rule::DirectMessages, Level::Instance)
    );
    assert_eq!(policy.decide(there, message(us)), PRIVATE);
    assert_eq!(
        policy.decide(there, Question::WhisperAloud { to: us }),
        TEXT
    );
    // How old someone has to be is by their own country, not the other person's.
    let young = person(From13To15);
    assert_eq!(policy.decide(young, Question::MakeAccount), Allow);
    let there = Question::SeeListing {
        by: us,
        audience: Audience::Mixed,
    };
    assert_eq!(policy.decide(young, there), Allow);
    let young = Person {
        country: gb,
        ..young
    };
    assert_eq!(
        policy.decide(young, Question::MakeAccount),
        no(Rule::MinimumAge, Level::Instance)
    );
}

#[test]
fn a_setting_about_a_place_cant_be_one_countrys() {
    let none = Tightening::default();
    assert!(none.is_about_people());
    for asked in [
        Tightening {
            audiences: Some(audiences(&[Audience::Mixed])),
            ..none
        },
        Tightening {
            photos: Some(Photos::Off),
            ..none
        },
        Tightening {
            names: Some(NameRules::Strict),
            ..none
        },
        Tightening {
            minor_links: Some(Permit::Off),
            ..none
        },
        Tightening {
            minor_paid: Some(Permit::Off),
            ..none
        },
        Tightening {
            protective_hold: Some(ProtectiveHold::On),
            ..none
        },
        Tightening {
            teens_only_staff: Some(TeensOnlyStaff::Vetted),
            ..none
        },
    ] {
        assert!(!asked.is_about_people(), "{asked:?}");
    }
}

#[test]
fn only_adults_with_an_account_a_day_old_list_games_unless_minors_can_be_suggested() {
    let list = |audience| Question::ListGame { audience };
    let old = |band| Person {
        account_hours: Some(24),
        ..person(band)
    };
    let young = no(Rule::MinorListings, Level::Instance);
    let wait = no(Rule::ListingWait, Level::Instance);
    let loose = policy(|s| s.minors_suggested = Permit::Allowed);
    for (band, expected) in [(From13To15, young), (From16To17, young), (Adult, Allow)] {
        assert_eq!(
            flagship().decide(old(band), list(Audience::Mixed)),
            expected
        );
        assert_eq!(loose.decide(old(band), list(Audience::Mixed)), Allow);
    }
    for hours in [None, Some(0), Some(23)] {
        let new = Person {
            account_hours: hours,
            ..person(Adult)
        };
        assert_eq!(flagship().decide(new, list(Audience::Mixed)), wait);
    }
    // One no minor would see is all someone held can list, and they aren't told why.
    let held = Person {
        held: true,
        ..old(Adult)
    };
    assert_eq!(flagship().decide(held, list(Audience::Mixed)), PRIVATE);
    assert_eq!(flagship().decide(held, list(Audience::AdultsOnly)), Allow);
}

#[test]
fn a_listing_is_seen_by_the_ages_it_is_for_and_not_across_a_block() {
    let teens = [From13To15, From16To17];
    for (audience, bands) in [
        (Audience::Mixed, &AgeBand::ALL[..]),
        (Audience::AdultsOnly, &[Adult]),
        (Audience::TeensOnly, &teens),
    ] {
        for band in AgeBand::ALL {
            let by = other(Adult, Strangers);
            let see = Question::SeeListing { by, audience };
            let seen = flagship().decide(person(band), see) == Allow;
            assert_eq!(seen, bands.contains(&band), "{audience:?} {band:?}");
            let by = Other {
                blocked: true,
                ..by
            };
            let see = Question::SeeListing { by, audience };
            assert_ne!(flagship().decide(person(band), see), Allow);
        }
    }
}
