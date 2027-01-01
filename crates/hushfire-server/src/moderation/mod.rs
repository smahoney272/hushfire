//! What people and moderators do to keep a place safe: blocks, reports, moderation actions, and
//! the audit log of what moderators and operators did
//! ([safety.md](../../../../docs/design/safety.md), sections 4, 5 and 8).
//!
//! The data and how it's kept is in [`store`] and [`audit`], and the web form for reports in
//! [`form`]. The instance's [`team`] handles reports as [`cases`] and takes [`actions`], over the
//! routes in [`desk`]. Everyone else sees what was decided about them through [`standing`]
//! ([ADR 0046](../../../../docs/adr/0046-cases-statements-and-appeals.md)). What a ban stops is the
//! policy engine's to say (ADR 0029).
//!
//! Types that hold people's own words or evidence have no `Debug`, so they can't be logged by
//! accident.

pub mod actions;
pub mod appeals;
pub mod audit;
pub mod bans;
pub mod blocks;
pub mod cases;
pub mod counts;
pub mod desk;
pub mod form;
pub mod handover;
pub mod photos;
pub mod protect;
pub mod protocol;
pub mod queues;
pub mod standing;
pub mod store;
pub mod team;
pub mod who;
pub mod words;

use uuid::Uuid;

use crate::room::protocol::{Introduction, PersonId};
use crate::safety::UnknownValue;

/// An enum stored as short names: every value, and to and from its name.
macro_rules! stored {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$doc:meta])* $variant:ident = $text:literal,)+ }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name { $($(#[$doc])* $variant,)+ }

        impl $name {
            /// Every value.
            pub const ALL: &[Self] = &[$(Self::$variant,)+];

            /// As it's stored.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text,)+ }
            }

            /// Reads a stored value.
            ///
            /// # Errors
            ///
            /// Returns [`UnknownValue`] if it isn't one.
            pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
                match stored {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(UnknownValue(stored.to_owned())),
                }
            }
        }
    };
}

/// Where a report belongs, or an action applies: a level of the scope chain (ADR 0017), and which
/// room, group or space it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// One room.
    Room(String),
    /// A group, and its rooms.
    Group(String),
    /// A space, and its groups.
    Space(String),
    /// Everywhere on the instance.
    Instance,
}

impl Scope {
    /// Its level, as it's stored.
    #[must_use]
    pub const fn level(&self) -> &'static str {
        match self {
            Self::Room(_) => "room",
            Self::Group(_) => "group",
            Self::Space(_) => "space",
            Self::Instance => "instance",
        }
    }

    /// Which room, group or space it is.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Room(id) | Self::Group(id) | Self::Space(id) => Some(id),
            Self::Instance => None,
        }
    }

    /// Reads a stored level and id.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if they don't make a scope.
    pub fn parse(level: &str, id: Option<String>) -> Result<Self, UnknownValue> {
        match (level, id) {
            ("room", Some(id)) => Ok(Self::Room(id)),
            ("group", Some(id)) => Ok(Self::Group(id)),
            ("space", Some(id)) => Ok(Self::Space(id)),
            ("instance", None) => Ok(Self::Instance),
            _ => Err(UnknownValue(level.to_owned())),
        }
    }
}

/// Someone a record is about. A guest is known only within the room the record names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Someone {
    /// Someone with an account.
    Account(Uuid),
    /// A guest in the record's room.
    Guest(PersonId),
}

/// Who did something that's recorded, read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    /// Someone still known.
    Known(Someone),
    /// Someone whose account has been deleted.
    FormerAccount,
    /// Nobody with a name here: a visitor to the web form, or an automatic check.
    Nobody,
}

stored! {
    /// What a report says is wrong (safety.md section 4).
    #[derive(serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[serde(rename_all = "kebab-case")]
    Category {
        /// Abuse of a real person, as opposed to in-character play.
        Abuse = "abuse",
        /// Slurs, misgendering or deadnaming, or threats to out or dox someone.
        IdentityHarassment = "identity-harassment",
        /// Sexual content involving minors, or an adult seeking contact with a minor.
        ChildSafety = "child-safety",
        /// Threats of real harm, or of self-harm.
        Threats = "threats",
        /// Intimate images shared without consent.
        IntimateImages = "intimate-images",
        /// Spam, scams and impersonation.
        Spam = "spam",
        /// Sharing hidden information outside the game, collusion, or several accounts.
        Cheating = "cheating",
        /// A player who seems too young.
        Underage = "underage",
        /// Copyright, or the content policy, for packs.
        ContentPolicy = "content-policy",
        /// Anything else.
        Other = "other",
    }
}

impl Category {
    /// Whether it goes straight to the operator's priority queue.
    #[must_use]
    pub const fn is_urgent(self) -> bool {
        matches!(
            self,
            Self::ChildSafety | Self::Threats | Self::IntimateImages
        )
    }
}

/// What a report is about. A thing is named by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum About {
    /// A person: their name, pronouns, picture or behaviour.
    Person,
    /// Something said in voice, which is never recorded.
    Voice,
    /// Whatever the reporter's words describe, from the web form.
    Described,
    /// A message in any channel.
    Message(String),
    /// A game's listing.
    Listing(String),
    /// A space.
    Space(String),
    /// A group.
    Group(String),
    /// A pack or setup.
    Pack(String),
    /// A shared recap or story.
    Recap(String),
    /// A name or pronouns the check refused, which someone asks to have allowed. It's named as it's
    /// compared.
    Name(String),
}

impl About {
    /// What kind of thing it is, as it's stored.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Voice => "voice",
            Self::Described => "described",
            Self::Message(_) => "message",
            Self::Listing(_) => "listing",
            Self::Space(_) => "space",
            Self::Group(_) => "group",
            Self::Pack(_) => "pack",
            Self::Recap(_) => "recap",
            Self::Name(_) => "name",
        }
    }

    /// The thing's id, if it's a thing.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Person | Self::Voice | Self::Described => None,
            Self::Message(id)
            | Self::Listing(id)
            | Self::Space(id)
            | Self::Group(id)
            | Self::Pack(id)
            | Self::Recap(id)
            | Self::Name(id) => Some(id),
        }
    }

    /// Reads a stored kind and id.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if they don't go together.
    pub fn parse(kind: &str, id: Option<String>) -> Result<Self, UnknownValue> {
        match (kind, id) {
            ("person", None) => Ok(Self::Person),
            ("voice", None) => Ok(Self::Voice),
            ("described", None) => Ok(Self::Described),
            ("message", Some(id)) => Ok(Self::Message(id)),
            ("listing", Some(id)) => Ok(Self::Listing(id)),
            ("space", Some(id)) => Ok(Self::Space(id)),
            ("group", Some(id)) => Ok(Self::Group(id)),
            ("pack", Some(id)) => Ok(Self::Pack(id)),
            ("recap", Some(id)) => Ok(Self::Recap(id)),
            ("name", Some(id)) => Ok(Self::Name(id)),
            _ => Err(UnknownValue(kind.to_owned())),
        }
    }
}

stored! {
    /// How far a report has got.
    #[derive(serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[serde(rename_all = "kebab-case")]
    Status {
        /// Nobody has taken it.
        Open = "open",
        /// A moderator is dealing with it.
        Claimed = "claimed",
        /// It's been decided.
        Closed = "closed",
    }
}

/// How long something lasts, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seconds(pub u32);

/// What a moderator does (safety.md section 5), lightest first for people, then for content, then
/// for a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Measure {
    /// A private note, which the person isn't told of.
    Note,
    /// A warning.
    Warning,
    /// They can't write in chat for a while.
    MuteChat(Seconds),
    /// They can't talk for a while.
    MuteVoice(Seconds),
    /// They can't talk.
    RemoveVoice,
    /// They're out of the game.
    RemoveFromGame,
    /// They can't come in, for a while or for good.
    Ban(Option<Seconds>),
    /// While an urgent report is reviewed, they can't contact minors outside games.
    ProtectiveHold,
    /// Their message is taken down.
    RemoveMessage(String),
    /// Their listing is hidden.
    HideListing(String),
    /// What they wrote about themselves as a host is hidden.
    HideHost(String),
    /// A setup or a listing's template they published is hidden.
    HideSetup(String),
    /// Their pack is unpublished.
    UnpublishPack(String),
    /// They must choose another name than this.
    ForceRename(Introduction),
    /// Nobody else can come into the room.
    LockRoom,
    /// The photo on their profile is taken down, and the same one can't be uploaded again.
    RemovePhoto,
}

impl Measure {
    /// Which kind it is.
    #[must_use]
    pub const fn kind(&self) -> MeasureKind {
        match self {
            Self::Note => MeasureKind::Note,
            Self::Warning => MeasureKind::Warning,
            Self::MuteChat(_) => MeasureKind::MuteChat,
            Self::MuteVoice(_) => MeasureKind::MuteVoice,
            Self::RemoveVoice => MeasureKind::RemoveVoice,
            Self::RemoveFromGame => MeasureKind::RemoveFromGame,
            Self::Ban(_) => MeasureKind::Ban,
            Self::ProtectiveHold => MeasureKind::ProtectiveHold,
            Self::RemoveMessage(_) => MeasureKind::RemoveMessage,
            Self::HideListing(_) => MeasureKind::HideListing,
            Self::HideHost(_) => MeasureKind::HideHost,
            Self::HideSetup(_) => MeasureKind::HideSetup,
            Self::UnpublishPack(_) => MeasureKind::UnpublishPack,
            Self::ForceRename(_) => MeasureKind::ForceRename,
            Self::LockRoom => MeasureKind::LockRoom,
            Self::RemovePhoto => MeasureKind::RemovePhoto,
        }
    }

    /// How long it lasts, if it ends by itself.
    #[must_use]
    pub const fn lasts(&self) -> Option<Seconds> {
        match self {
            Self::MuteChat(lasts) | Self::MuteVoice(lasts) => Some(*lasts),
            Self::Ban(lasts) => *lasts,
            _ => None,
        }
    }

    /// The message, listing, host's words, setup or pack it's done to.
    #[must_use]
    pub fn content(&self) -> Option<&str> {
        match self {
            Self::RemoveMessage(id)
            | Self::HideListing(id)
            | Self::HideHost(id)
            | Self::HideSetup(id)
            | Self::UnpublishPack(id) => Some(id),
            _ => None,
        }
    }

    /// What they were called, if they must choose another name.
    #[must_use]
    pub const fn called(&self) -> Option<&Introduction> {
        match self {
            Self::ForceRename(called) => Some(called),
            _ => None,
        }
    }
}

stored! {
    /// The kinds of [`Measure`].
    #[derive(serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[serde(rename_all = "kebab-case")]
    MeasureKind {
        /// [`Measure::Note`].
        Note = "note",
        /// [`Measure::Warning`].
        Warning = "warning",
        /// [`Measure::MuteChat`].
        MuteChat = "mute-chat",
        /// [`Measure::MuteVoice`].
        MuteVoice = "mute-voice",
        /// [`Measure::RemoveVoice`].
        RemoveVoice = "remove-voice",
        /// [`Measure::RemoveFromGame`].
        RemoveFromGame = "remove-from-game",
        /// [`Measure::Ban`].
        Ban = "ban",
        /// [`Measure::ProtectiveHold`].
        ProtectiveHold = "protective-hold",
        /// [`Measure::RemoveMessage`].
        RemoveMessage = "remove-message",
        /// [`Measure::HideListing`].
        HideListing = "hide-listing",
        /// [`Measure::HideHost`].
        HideHost = "hide-host",
        /// [`Measure::HideSetup`].
        HideSetup = "hide-setup",
        /// [`Measure::UnpublishPack`].
        UnpublishPack = "unpublish-pack",
        /// [`Measure::ForceRename`].
        ForceRename = "force-rename",
        /// [`Measure::LockRoom`].
        LockRoom = "lock-room",
        /// [`Measure::RemovePhoto`].
        RemovePhoto = "remove-photo",
    }
}

stored! {
    /// The role someone acted in, which the audit log keeps as it was at the time.
    #[derive(serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[serde(rename_all = "kebab-case")]
    Role {
        /// The Narrator, in their own game.
        Narrator = "narrator",
        /// A moderator.
        Moderator = "moderator",
        /// An admin of a group or space.
        Admin = "admin",
        /// The instance's operator, or one of their team.
        Operator = "operator",
        /// Someone the operator lets read the whole audit log, to check them. It changes nothing.
        Auditor = "auditor",
    }
}

stored! {
    /// Whom a case can be reported to outside the instance.
    #[derive(serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[serde(rename_all = "kebab-case")]
    Authority {
        /// The US reporting centre for the sexual exploitation of children.
        Ncmec = "ncmec",
        /// The UK's National Crime Agency.
        Nca = "nca",
        /// A police force.
        Police = "police",
        /// Anyone else.
        Other = "other",
    }
}

/// Who did something that goes in the audit log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// Someone, in the role they had.
    Person(Someone, Role),
    /// An automatic check.
    System,
}

stored! {
    /// What an audit entry says was done. Each feature that must be audited adds its own.
    #[derive(serde::Serialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[serde(rename_all = "kebab-case")]
    Audited {
        /// A moderation action was taken.
        ActionTaken = "action-taken",
        /// A moderator said a name is fine here whatever the lists say, or no longer is. The thing
        /// is the name, as it's compared.
        NameAllowed = "name-allowed",
        /// A moderation action was ended early.
        ActionLifted = "action-lifted",
        /// A safety setting was changed. The thing is the setting's name.
        SafetyChanged = "safety-changed",
        /// A game was turned off, or offered again. The thing is its id.
        GameChanged = "game-changed",
        /// An operator installed a pack, or another version of it. The thing is the pack's id.
        PackInstalled = "pack-installed",
        /// An operator removed a pack. The thing is its id.
        PackRemoved = "pack-removed",
        /// A space asked for a pack of its own to be offered to everyone. The thing is its id.
        PackAsked = "pack-asked",
        /// An operator trusted someone to publish packs without waiting.
        PublisherTrusted = "publisher-trusted",
        /// An operator stopped trusting someone to.
        PublisherUntrusted = "publisher-untrusted",
        /// A space asked for a pack with scripts for itself. The thing is its id.
        PackWanted = "pack-wanted",
        /// An operator said no to a pack a space asked about. The thing is its id.
        PackRefused = "pack-refused",
        /// A space's moderator took out a setup someone else shared there. The thing is its name.
        SetupRemoved = "setup-removed",
        /// A space's moderator took out what someone else shared there to list games from. The thing is its name.
        TemplateRemoved = "template-removed",
        /// A space started a league. The thing is its name.
        LeagueMade = "league-made",
        /// A space started the next season of a league. The thing is the league's name.
        LeagueSeason = "league-season",
        /// A space deleted a league, with its standings. The thing is its name.
        LeagueRemoved = "league-removed",
        /// Wrote to a member as one of a space's moderators.
        MemberWritten = "member-written",
        /// A moderator took down a game someone else listed. The thing is its title.
        ListingRemoved = "listing-removed",
        /// A space began or stopped listing its games for everyone.
        ListingGamesChanged = "listing-games-changed",
        /// A space had its roles follow a Discord server's, or stopped them.
        DiscordRolesChanged = "discord-roles-changed",
        /// A space changed who can look back on its games.
        RecapsChanged = "recaps-changed",
        /// A space changed how long it keeps things.
        KeepingChanged = "keeping-changed",
        /// An operator announced something to everyone, or removed what was announced.
        Announced = "announced",
        /// An operator planned a restart, or called it off.
        RestartPlanned = "restart-planned",
        /// The operator or an auditor read the audit log.
        LogRead = "log-read",
        /// Someone read a report with its evidence.
        EvidenceRead = "evidence-read",
        /// A moderator read the whole game a case came from.
        RecordRead = "record-read",
        /// A moderator read the names someone goes by, and those they did.
        NamesRead = "names-read",
        /// A case was decided.
        CaseClosed = "case-closed",
        /// A case moved up to a space's queue or the instance's.
        CaseMoved = "case-moved",
        /// An appeal went from a space's or a group's moderators to the instance's team.
        AppealMoved = "appeal-moved",
        /// An operator downloaded a case to hand it over.
        EvidenceExported = "evidence-exported",
        /// An operator recorded that a case was reported to someone outside the instance.
        CaseReferred = "case-referred",
        /// A case is kept whatever its age, or no longer is.
        HoldChanged = "hold-changed",
        /// An appeal was decided. The thing is the action's id.
        AppealDecided = "appeal-decided",
        /// Someone joined or left the instance's team, or changed role in it.
        TeamChanged = "team-changed",
        /// The checklist for teens-only spaces changed.
        SafeguardingChanged = "safeguarding-changed",
        /// An operator recorded that someone was vetted, or no longer is.
        VettingChanged = "vetting-changed",
        /// An operator finished setting the instance up, which opened it.
        InstanceOpened = "instance-opened",
        /// Someone made a space or a group.
        PlaceMade = "place-made",
        /// A space or a group got another name.
        PlaceRenamed = "place-renamed",
        /// How people get into a group changed.
        JoiningChanged = "joining-changed",
        /// A space or a group was deleted.
        PlaceDeleted = "place-deleted",
        /// Someone was given a role in a space or a group, or lost one.
        RoleChanged = "role-changed",
        /// A space made a role of its own.
        RoleMade = "role-made",
        /// A space changed what one of its own roles is called or does.
        RoleEdited = "role-edited",
        /// A space deleted a role of its own.
        RoleDeleted = "role-deleted",
        /// A space changed what it calls a built-in role.
        RoleRenamed = "role-renamed",
        /// Someone was taken out of a space or a group.
        MemberRemoved = "member-removed",
        /// A space's moderator noted something about a member. Not what.
        MemberNoted = "member-noted",
        /// A space's moderator removed such a note.
        MemberNoteRemoved = "member-note-removed",
        /// A Narrator locked their room or unlocked it. A moderator's lock is an action.
        LockChanged = "lock-changed",
        /// Someone began or stopped running a room's games, or took the lead.
        NarratorsChanged = "narrators-changed",
        /// A moderator put right a game the rules ran.
        GameCorrected = "game-corrected",
        /// A Narrator let someone do more or less in voice.
        VoiceLimited = "voice-limited",
        /// A Narrator stopped someone writing in their room's chat, or let them again.
        ChatMuted = "chat-muted",
        /// Whoever leads a room sent someone out of it.
        PersonRemoved = "person-removed",
        /// Someone asked for their account to be deleted.
        DeletionAsked = "deletion-asked",
        /// Someone said they're younger than their account did.
        AgeCorrected = "age-corrected",
        /// A moderator agreed that someone is older.
        AgeAgreed = "age-agreed",
        /// A moderator didn't agree that someone is older.
        AgeRefused = "age-refused",
        /// Someone corrected their account's country.
        CountryChanged = "country-changed",
        /// An operator changed the words moderators can start a statement from.
        StatementChanged = "statement-changed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_names_read_back() {
        for &category in Category::ALL {
            assert_eq!(Category::parse(category.as_str()), Ok(category));
        }
        for &kind in MeasureKind::ALL {
            assert_eq!(MeasureKind::parse(kind.as_str()), Ok(kind));
        }
        for &role in Role::ALL {
            assert_eq!(Role::parse(role.as_str()), Ok(role));
        }
        assert!(Category::parse("rude").is_err());
    }

    #[test]
    fn a_scope_has_an_id_unless_its_the_instance() {
        for scope in [
            Scope::Room("r".to_owned()),
            Scope::Group("g".to_owned()),
            Scope::Space("s".to_owned()),
            Scope::Instance,
        ] {
            let id = scope.id().map(str::to_owned);
            assert_eq!(Scope::parse(scope.level(), id), Ok(scope));
        }
        assert!(Scope::parse("room", None).is_err());
        assert!(Scope::parse("instance", Some("x".to_owned())).is_err());
    }

    #[test]
    fn child_safety_threats_and_intimate_images_are_urgent() {
        let urgent: Vec<&str> = Category::ALL
            .iter()
            .filter(|c| c.is_urgent())
            .map(|c| c.as_str())
            .collect();
        assert_eq!(urgent, ["child-safety", "threats", "intimate-images"]);
    }
}
