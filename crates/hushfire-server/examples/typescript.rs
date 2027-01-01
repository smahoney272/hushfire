//! Writes the TypeScript types of what browsers and rooms say to each other, besides the game, to
//! `apps/web/src/room/generated`, of accounts and signing in to `apps/web/src/account/generated`,
//! of the web form for reports to `apps/web/src/report/generated`, of moderation to
//! `apps/web/src/moderation/generated`, of the Safety settings page to
//! `apps/web/src/safety/generated`, of spaces to `apps/web/src/spaces/generated`, of games listed for everyone to
//! `apps/web/src/directory/generated`, of first start to `apps/web/src/setup/generated`, and of the
//! operator console to `apps/web/src/console/generated`. Run it after changing `src/room/protocol.rs`, `src/safety/`,
//! `src/account/protocol.rs`, `src/moderation/form.rs`, `src/moderation/protocol.rs`,
//! `src/setup/protocol.rs`,
//! `src/spaces/protocol.rs`, `src/listings/protocol.rs`, `src/news/protocol.rs`, `src/console/protocol.rs` or `src/names/`:
//!
//! ```sh
//! cargo run -p hushfire-server --features ts --example protocol-typescript
//! ```
//!
//! CI runs it and fails if the committed file differs.

use std::path::Path;

use hushfire_engine::screen::typescript::Declarations;
use hushfire_maker::{
    Base, How, NewRole, Only, Pattern, Recipe, RecipeProblem, Rule, Then, Votes, When, Who,
};
use hushfire_server::account::protocol::{
    AccountRefusal, AccountRoom, AccountView, AgeCorrected, ChoosingCountry, DeletionStarted,
    DiscordCode, DiscordStart, DiscordVerified, EmailCode, EmailRequest, EmailSent, KeepSeat,
    KudosCount, NewPasskey, PasskeyAnswer, PasskeyChallenge, PasskeySignUp, RecoveryCode,
    RecoveryCodes, SessionView, SignUp, Ticket, Verified,
};
use hushfire_server::console::protocol::{
    Announcing, Appointing, ChangingCountry, ChangingSafety, ChangingWords, ConsoleCountries,
    ConsoleRefusal, ConsoleSafeguarding, ConsoleSafety, Dashboard, FillingIn, GameOffer,
    GivingOwner, LogPage, OwnerlessSpace, PlaceLog, PlanningRestart, PublisherRow, TeamRow,
    Trusting, Vetting,
};
use hushfire_server::discord::api::DiscordServer;
use hushfire_server::discord::posts::DiscordChannel;
use hushfire_server::friends::protocol::{Befriending, FriendsView};
use hushfire_server::kept::protocol::{
    KeptSetup, Liking, PublishRefusal, PublishedSetups, RemovingSetup, SharedSetup,
};
use hushfire_server::listings::protocol::{
    CalendarLink, ChoosingChannel, Directory, Features, Follow, Following, HostView, HostWords,
    Invitations, InvitingTo, KeepingTemplate, LateHours, LinkTo, Listed, Listing, ListsGames,
    OnDiscord, OwnHostWords, OwnRecord, SavedSearch, Saving, Search, SearchTells, SeatView,
    SeriesView, Taken, TakingSeat, TemplateRan, Templates, TurnoutCounts,
};
use hushfire_server::messages::protocol::{
    Addressing, Conversation, ConversationView, MessageRefusal, Opened, Reading, Sending,
    TeamThread, TeamThreadView, WritingTo,
};
use hushfire_server::moderation::counts::MonthCount;
use hushfire_server::moderation::form::{ReportMade, ReportRefusal, ThingReport, WebReport};
use hushfire_server::moderation::protocol::{
    Acting, Agreeing, AllowingName, Appealing, Banning, Because, Block, CaseView, Deciding, Desk,
    FullRecord, Holding, KnownNames, ModerationRefusal, PlaceDesk, Referring, ReportProgress,
    Statement,
};
use hushfire_server::moderation::words::StatementWords;
use hushfire_server::names::review::AskingReview;
use hushfire_server::news::protocol::{NewsByEmail, NewsItem, SeenNews};
use hushfire_server::notices::Notices;
use hushfire_server::packs::protocol::{
    AnsweringPack, AskingForPack, PackAbout, PackReport, PackRequest, PackWaiting, RemovingPack,
    SpacePack,
};
use hushfire_server::played::protocol::{
    Chapter, ChooseRecaps, GameThere, KeepsGames, RecapView, SharedRecap, SharingGame, SpaceStats,
    WritesNote, YourGames,
};
use hushfire_server::reach::protocol::{Doing, Reach};
use hushfire_server::room::protocol::{
    Admission, Introduction, Joining, Opening, QuickPlay, Refusal, Restored, Restoring,
    RoomMessage, RoomRequest, WaitingToPlay,
};
use hushfire_server::safety::{Audience, SafetyPage};
use hushfire_server::setup::protocol::{
    FinishingSetup, SetupChoices, SetupCode, SetupProgress, SetupRefusal,
};
use hushfire_server::shown::protocol::{OwnShown, PersonView, Shows};
use hushfire_server::spaces::discord_roles::protocol::{
    ChoosingRoles, DiscordRolesView, FollowingDiscord,
};
use hushfire_server::spaces::protocol::{
    ChangingJoining, ComingGame, DefiningRole, FollowingInvite, GivingCustomRole, GivingRole,
    GroupView, InviteView, Inviting, Leagues, MakingGroup, MakingLeague, MakingSpace, MemberNote,
    MySpaces, Naming, NamingRole, NextSeason, Noting, RemovingMember, SpaceEntered, SpaceRefusal,
    SpaceView,
};
use hushfire_server::updates::UpdateCheck;

fn main() -> std::io::Result<()> {
    let mut types = Declarations::default();
    types.add::<RoomRequest>();
    types.add::<RoomMessage>();
    types.add::<Introduction>();
    types.add::<QuickPlay>();
    types.add::<WaitingToPlay>();
    types.add::<Joining>();
    types.add::<Opening>();
    types.add::<Admission>();
    types.add::<Refusal>();
    types.add::<Restoring>();
    types.add::<Restored>();
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/src");
    write(&web.join("room/generated/protocol.ts"), &types)?;

    let mut report = Declarations::default();
    report.add::<WebReport>();
    report.add::<ThingReport>();
    report.add::<ReportRefusal>();
    report.add::<ReportMade>();
    report.add::<AskingReview>();
    std::fs::create_dir_all(web.join("report/generated"))?;
    write(&web.join("report/generated/protocol.ts"), &report)?;

    let mut moderation = Declarations::default();
    moderation.add::<Desk>();
    moderation.add::<PlaceDesk>();
    moderation.add::<CaseView>();
    moderation.add::<Acting>();
    moderation.add::<Banning>();
    moderation.add::<Because>();
    moderation.add::<AllowingName>();
    moderation.add::<Holding>();
    moderation.add::<Referring>();
    moderation.add::<Deciding>();
    moderation.add::<Agreeing>();
    moderation.add::<FullRecord>();
    moderation.add::<KnownNames>();
    moderation.add::<Statement>();
    moderation.add::<StatementWords>();
    moderation.add::<Appealing>();
    moderation.add::<Block>();
    moderation.add::<ReportProgress>();
    moderation.add::<ModerationRefusal>();
    std::fs::create_dir_all(web.join("moderation/generated"))?;
    write(&web.join("moderation/generated/protocol.ts"), &moderation)?;

    let mut safety = Declarations::default();
    safety.add::<Audience>();
    safety.add::<SafetyPage>();
    std::fs::create_dir_all(web.join("safety/generated"))?;
    write(&web.join("safety/generated/protocol.ts"), &safety)?;

    let mut setup = Declarations::default();
    setup.add::<SetupProgress>();
    setup.add::<SetupCode>();
    setup.add::<SetupChoices>();
    setup.add::<FinishingSetup>();
    setup.add::<SetupRefusal>();
    std::fs::create_dir_all(web.join("setup/generated"))?;
    write(&web.join("setup/generated/protocol.ts"), &setup)?;

    write_spaces(&web)?;

    write_packs(&web)?;

    let mut maker = Declarations::default();
    maker.add::<Votes>();
    maker.add::<Rule>();
    maker.add::<When>();
    maker.add::<Who>();
    maker.add::<How>();
    maker.add::<Only>();
    maker.add::<Then>();
    maker.add::<Pattern>();
    maker.add::<NewRole>();
    maker.add::<Recipe>();
    maker.add::<RecipeProblem>();
    maker.add::<Base>();
    write(&web.join("packs/generated/maker.ts"), &maker)?;

    let mut kept = Declarations::default();
    kept.add::<KeptSetup>();
    kept.add::<SharedSetup>();
    kept.add::<PublishedSetups>();
    kept.add::<PublishRefusal>();
    kept.add::<Liking>();
    kept.add::<RemovingSetup>();
    std::fs::create_dir_all(web.join("setups/generated"))?;
    write(&web.join("setups/generated/protocol.ts"), &kept)?;

    let mut directory = Declarations::default();
    directory.add::<Listing>();
    directory.add::<Listed>();
    directory.add::<LateHours>();
    directory.add::<ListsGames>();
    directory.add::<Features>();
    directory.add::<Search>();
    directory.add::<Saving>();
    directory.add::<TakingSeat>();
    directory.add::<Invitations>();
    directory.add::<InvitingTo>();
    directory.add::<LinkTo>();
    directory.add::<Taken>();
    directory.add::<SeatView>();
    directory.add::<TurnoutCounts>();
    directory.add::<OwnRecord>();
    directory.add::<SavedSearch>();
    directory.add::<CalendarLink>();
    directory.add::<SearchTells>();
    directory.add::<Following>();
    directory.add::<Follow>();
    directory.add::<NewsItem>();
    directory.add::<SeenNews>();
    directory.add::<NewsByEmail>();
    directory.add::<Directory>();
    directory.add::<SeriesView>();
    directory.add::<Templates>();
    directory.add::<KeepingTemplate>();
    directory.add::<TemplateRan>();
    directory.add::<HostView>();
    directory.add::<HostWords>();
    directory.add::<OwnHostWords>();
    std::fs::create_dir_all(web.join("directory/generated"))?;
    write(&web.join("directory/generated/protocol.ts"), &directory)?;

    let mut console = Declarations::default();
    console.add::<Dashboard>();
    console.add::<UpdateCheck>();
    console.add::<GameOffer>();
    console.add::<Notices>();
    console.add::<Announcing>();
    console.add::<PlanningRestart>();
    console.add::<TeamRow>();
    console.add::<PublisherRow>();
    console.add::<Trusting>();
    console.add::<Appointing>();
    console.add::<LogPage>();
    console.add::<PlaceLog>();
    console.add::<OwnerlessSpace>();
    console.add::<GivingOwner>();
    console.add::<ConsoleSafeguarding>();
    console.add::<FillingIn>();
    console.add::<Vetting>();
    console.add::<ConsoleSafety>();
    console.add::<ConsoleCountries>();
    console.add::<ChangingCountry>();
    console.add::<ChangingWords>();
    console.add::<MonthCount>();
    console.add::<ChangingSafety>();
    console.add::<ConsoleRefusal>();
    std::fs::create_dir_all(web.join("console/generated"))?;
    write(&web.join("console/generated/protocol.ts"), &console)?;

    let mut account = Declarations::default();
    account.add::<EmailRequest>();
    account.add::<EmailSent>();
    account.add::<EmailCode>();
    account.add::<Verified>();
    account.add::<SignUp>();
    account.add::<RecoveryCode>();
    account.add::<PasskeyChallenge>();
    account.add::<PasskeyAnswer>();
    account.add::<PasskeySignUp>();
    account.add::<NewPasskey>();
    account.add::<DiscordStart>();
    account.add::<DiscordCode>();
    account.add::<DiscordVerified>();
    account.add::<AccountView>();
    account.add::<KudosCount>();
    account.add::<SessionView>();
    account.add::<RecoveryCodes>();
    account.add::<DeletionStarted>();
    account.add::<AgeCorrected>();
    account.add::<ChoosingCountry>();
    account.add::<Ticket>();
    account.add::<AccountRoom>();
    account.add::<KeepSeat>();
    account.add::<AccountRefusal>();
    std::fs::create_dir_all(web.join("account/generated"))?;
    write(&web.join("account/generated/protocol.ts"), &account)
}

fn write_spaces(web: &Path) -> std::io::Result<()> {
    let mut spaces = Declarations::default();
    spaces.add::<MySpaces>();
    spaces.add::<MakingSpace>();
    spaces.add::<SpaceEntered>();
    spaces.add::<SpaceView>();
    spaces.add::<OnDiscord>();
    spaces.add::<ChoosingChannel>();
    spaces.add::<DiscordChannel>();
    spaces.add::<DiscordServer>();
    spaces.add::<DiscordRolesView>();
    spaces.add::<ChoosingRoles>();
    spaces.add::<FollowingDiscord>();
    spaces.add::<Leagues>();
    spaces.add::<MakingLeague>();
    spaces.add::<NextSeason>();
    spaces.add::<Naming>();
    spaces.add::<Inviting>();
    spaces.add::<GivingRole>();
    spaces.add::<DefiningRole>();
    spaces.add::<NamingRole>();
    spaces.add::<GivingCustomRole>();
    spaces.add::<RemovingMember>();
    spaces.add::<InviteView>();
    spaces.add::<FollowingInvite>();
    spaces.add::<MakingGroup>();
    spaces.add::<ChangingJoining>();
    spaces.add::<GroupView>();
    spaces.add::<Befriending>();
    spaces.add::<FriendsView>();
    spaces.add::<Addressing>();
    spaces.add::<Conversation>();
    spaces.add::<TeamThread>();
    spaces.add::<TeamThreadView>();
    spaces.add::<WritingTo>();
    spaces.add::<ConversationView>();
    spaces.add::<MessageRefusal>();
    spaces.add::<Opened>();
    spaces.add::<Reading>();
    spaces.add::<Doing>();
    spaces.add::<Reach>();
    spaces.add::<YourGames>();
    spaces.add::<KeepsGames>();
    spaces.add::<RecapView>();
    spaces.add::<Chapter>();
    spaces.add::<GameThere>();
    spaces.add::<SpaceStats>();
    spaces.add::<ComingGame>();
    spaces.add::<ChooseRecaps>();
    spaces.add::<WritesNote>();
    spaces.add::<SharedRecap>();
    spaces.add::<SharingGame>();
    spaces.add::<PersonView>();
    spaces.add::<OwnShown>();
    spaces.add::<Shows>();
    spaces.add::<Sending>();
    spaces.add::<MemberNote>();
    spaces.add::<Noting>();
    spaces.add::<SpaceRefusal>();
    std::fs::create_dir_all(web.join("spaces/generated"))?;
    write(&web.join("spaces/generated/protocol.ts"), &spaces)
}

fn write_packs(web: &Path) -> std::io::Result<()> {
    let mut packs = Declarations::default();
    packs.add::<PackAbout>();
    packs.add::<PackReport>();
    packs.add::<RemovingPack>();
    packs.add::<SpacePack>();
    packs.add::<PackRequest>();
    packs.add::<AskingForPack>();
    packs.add::<PackWaiting>();
    packs.add::<AnsweringPack>();
    std::fs::create_dir_all(web.join("packs/generated"))?;
    write(&web.join("packs/generated/protocol.ts"), &packs)
}

fn write(path: &Path, types: &Declarations) -> std::io::Result<()> {
    std::fs::write(
        path,
        format!(
            "// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. \
             Don't edit.\n{types}"
        ),
    )
}
