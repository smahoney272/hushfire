//! Games listed for people outside the space they're in
//! ([ADR 0113](../../../../docs/adr/0113-public-listings.md)).
//!
//! Visibility: a listing is shown only to someone signed in whom it's for. Everything that shows one asks
//! [`Looking::shown`], which checks the space, whoever runs the game and whoever's looking, as they are now. One
//! that isn't shown is never mentioned, and asking for it is answered as if it weren't there.

mod featured;
mod feed;
mod follows;
pub(crate) mod hosts;
mod posted;
pub mod protocol;
mod records;
pub(crate) mod reports;
mod saved;
mod search;
mod seats;
mod series;
mod store;
pub(crate) mod template_games;
pub(crate) mod templates;

use std::collections::{BTreeMap, BTreeSet};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use uuid::Uuid;

use hushfire_board::check;

use crate::AppState;
use crate::account::kudos;
use crate::account::{self, session};
use crate::config::OnlineRooms;
use crate::db::{self, TenantTx};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Audited, blocks};
use crate::names::Verdict;
use crate::news;
use crate::room::identity::{showable, tidy};
use crate::room::listed;
use crate::safety::{
    AgeBand, Audience, Decision, Other, Person, Policy, Question, Refusal, Rule, Tie,
};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{
    No, SignedIn, allowed, audience_of, begin, check_place_name, unavailable,
};
use crate::spaces::store::{access, entry, space_of};
use crate::spaces::{GroupId, Permission, Place, SpaceId};
use crate::tenant::TenantId;
use protocol::{Cost, LateHours, Listed, Listing, ListingView, ListsGames, Saying, SeatState};
use store::Row;

pub(crate) use feed::{has_feed, in_feed_now, in_the_feed};
pub use follows::Followed;
pub(crate) use follows::{follows_of, part as unfollow};
pub use hosts::HostData;
pub use posted::post_all as post_on_discord;
pub(crate) use posted::{keep_posted, on_discord_now};
pub(crate) use records::{came, games_of, of_one as record_of};
pub use seats::move_waitlists;
pub(crate) use seats::{Comes, comes_to, keep_moving, part};
pub use store::sweep;
pub(crate) use store::{late_hours, lists_games};
pub use template_games::TemplateGameData;
pub use templates::TemplateData;

/// The most an account can have waiting to start.
const MOST_WAITING: i64 = 10;
/// The same for someone new to listed games, unless the space trusts them to run its own.
const MOST_WAITING_NEW: i64 = 2;
/// How far ahead a game can be listed, in days.
const DAYS_AHEAD: i64 = 90;
/// The longest a game can last, in minutes.
const LONGEST: u16 = 24 * 60;
/// The most people one can seat.
const MOST_SEATS: u8 = 50;
/// The most people who can stand by for one.
pub(crate) const MOST_STANDBY: u8 = 5;
/// The longest description, in characters.
const MAX_ABOUT: usize = 500;
/// The most questions one can ask.
const MOST_QUESTIONS: usize = 3;
/// The longest question, in characters.
const MAX_QUESTION: usize = 100;
/// The longest name for an area, in characters.
const MAX_AREA: usize = 60;
/// The longest an address can be, in characters.
const MAX_ADDRESS: usize = 200;
/// The longest price, in characters.
const MAX_PRICE: usize = 30;
/// When a space can say it's late to give up a seat, in hours before the start.
const LATE_HOURS: [i16; 5] = [2, 6, 12, 24, 48];
/// How many are shown at once.
const PAGE: usize = 50;

/// Whether the instance lists games.
fn listed_here(state: &AppState) -> bool {
    let settings = &state.tenant.settings;
    settings.rooms.online == OnlineRooms::Public && settings.accounts.on()
}

/// The routes, if the instance lists games.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !listed_here(state) {
        return Router::new();
    }
    let own = Router::new()
        .route("/api/listings/find", post(search::find))
        .route("/api/listings/{listing}", get(listing).post(change))
        .route("/api/listings/{listing}/remove", post(remove))
        .route("/api/listings/{listing}/featured", post(featured::feature))
        .route("/api/spaces/{space}/coming", get(featured::coming))
        .route("/api/listings/{listing}/room", post(listed::enter))
        .route("/api/listings/{listing}/report", post(reports::report))
        .route("/api/listings/{listing}/host", get(hosts::host))
        .route("/api/listings/{listing}/follow", post(follows::follow))
        .route("/api/series", get(series::own))
        .route("/api/account/templates", get(template_games::own))
        .route("/api/series/{series}/stop", post(series::stop))
        .route("/api/follows", get(follows::follows))
        .route("/api/follows/{follow}/remove", post(follows::remove))
        .route(
            "/api/spaces/{space}/host",
            get(hosts::own).post(hosts::write),
        )
        .route("/api/spaces/{space}/listings", post(make_in_space))
        .route("/api/groups/{group}/listings", post(make_in_group))
        .route("/api/spaces/{space}/lists-games", post(set_lists_games))
        .route("/api/spaces/{space}/in-feed", post(feed::set_in_feed))
        .route("/api/spaces/{space}/late-hours", post(set_late_hours))
        .merge(saved::routes())
        .merge(posted::routes(state))
        .merge(templates::routes())
        .merge(seats::routes())
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ));
    // A calendar app isn't on this site and sends no cookie. Its link is all it has.
    let own = own.merge(saved::calendar_route());
    if feed::has_feed(state) {
        own.route("/api/feed", get(feed::feed))
    } else {
        own
    }
}

/// Someone looking for a game, and what's been found out so far about the places and people it's asked about.
struct Looking<'a> {
    state: &'a AppState,
    me: Uuid,
    who: Person,
    places: BTreeMap<Place, Option<Audience>>,
    policies: BTreeMap<Place, Policy>,
    /// Where whoever's looking chooses which games are featured.
    features: BTreeSet<Place>,
    makers: BTreeMap<(Place, Uuid), Option<(Other, bool)>>,
}

/// An account as the safety rules see it, or `None` if it's gone.
async fn person(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Person>, sqlx::Error> {
    let Some(row) = account::store::account(tx, tenant, account).await? else {
        return Ok(None);
    };
    account::person(tx, tenant, &row).await.map(Some)
}

/// Whom games in a place are for, unless the instance has stopped offering that.
fn audience_in(policy: &Policy) -> Option<Audience> {
    let audience = audience_of(policy)?;
    policy.place_room(audience).ok()
}

/// Whether strangers can be asked to a game for this audience, wherever it says it's played. They're asked to meet in
/// person only where nobody's under 18. A place's audience can change after a listing's made, so this is asked again
/// whenever one's shown.
fn may_meet(audience: Audience, says: &Saying) -> bool {
    says.area.is_none() || audience == Audience::AdultsOnly
}

/// An area with its name tidied, or `None` if it can't be one. An address has a number in it, and so does a postcode.
fn area(given: &str) -> Option<String> {
    let area = tidy(given);
    let named = area.chars().any(char::is_alphabetic)
        && !area.chars().any(char::is_numeric)
        && area.chars().count() <= MAX_AREA
        && showable(&area);
    named.then_some(area)
}

/// What a game costs, tidied, or `None` if it isn't a price and an address to pay at.
fn cost(given: &Cost) -> Option<Cost> {
    let (price, page) = (tidy(&given.price), given.page.trim().to_owned());
    let fits = !price.is_empty()
        && price.chars().count() <= MAX_PRICE
        && showable(&price)
        && hosts::is_link(&page);
    fits.then_some(Cost { price, page })
}

impl<'a> Looking<'a> {
    async fn new(state: &'a AppState, tx: &mut TenantTx, me: Uuid) -> Result<Self, No> {
        let who = person(tx, &state.tenant.id, me).await?;
        Ok(Self::of(state, me, who.ok_or(No(SpaceRefused::SignedOut))?))
    }

    fn of(state: &'a AppState, me: Uuid, who: Person) -> Self {
        Self {
            state,
            me,
            who,
            places: BTreeMap::new(),
            policies: BTreeMap::new(),
            features: BTreeSet::new(),
            makers: BTreeMap::new(),
        }
    }

    /// Whom a place's games are for, unless they're kept from whoever's looking. Those of a teens-only one are kept from
    /// every adult who doesn't help run it.
    async fn place(&mut self, tx: &mut TenantTx, place: Place) -> Result<Option<Audience>, No> {
        if let Some(known) = self.places.get(&place) {
            return Ok(*known);
        }
        let policy = self.state.rules.read_in(place).await?;
        let theirs = access(tx, &self.state.tenant.id, self.me, place).await?;
        if theirs
            .as_ref()
            .is_some_and(|one| one.may(Permission::ChangeSettings))
        {
            self.features.insert(place);
        }
        let out = theirs.is_none_or(|one| one.banned.is_some() || one.kept_out.is_some());
        let audience = audience_in(&policy).filter(|_| !out);
        self.places.insert(place, audience);
        self.policies.insert(place, policy);
        Ok(audience)
    }

    /// Whether a listing there can still say this. What a place allows can change after one's made.
    fn lists(&self, place: Place, audience: Audience, says: &Saying) -> bool {
        let policy = self.policies.get(&place);
        may_meet(audience, says)
            && (says.cost.is_none() || policy.is_some_and(|policy| policy.lists_paid(audience)))
            && (says.stream.is_none()
                || policy.is_some_and(|policy| policy.lists_streams(audience)))
    }

    /// Whoever made a listing, as whoever's looking may meet them, and whether the space trusts them to run its games. It's
    /// `None` if they couldn't make it now.
    async fn maker(
        &mut self,
        tx: &mut TenantTx,
        (place, audience): (Place, Audience),
        by: Uuid,
    ) -> Result<Option<(Other, bool)>, No> {
        if let Some(known) = self.makers.get(&(place, by)) {
            return Ok(*known);
        }
        let tenant = &self.state.tenant.id;
        let theirs = access(tx, tenant, by, place).await?;
        let runs = theirs
            .as_ref()
            .is_some_and(|access| access.may(Permission::RunGames));
        let trusted = theirs.is_some_and(|access| access.trusted());
        let them = person(tx, tenant, by).await?.filter(|_| runs);
        let lists = |them: &Person| {
            let audience = Policy::audience_within(*them, audience);
            let asked = Question::ListGame { audience };
            let policy = self.policies.get(&place);
            policy.is_some_and(|policy| policy.decide(*them, asked) == Decision::Allow)
        };
        let known = match them.filter(lists) {
            None => None,
            Some(them) => Some((
                Other {
                    band: them.age.band,
                    tie: Tie::Strangers,
                    blocked: !blocks::between(tx, tenant, self.me, &[by])
                        .await?
                        .is_empty(),
                    country: them.country,
                },
                trusted,
            )),
        };
        self.makers.insert((place, by), known);
        Ok(known)
    }

    /// A listing as whoever's looking sees it, if it's for them.
    async fn shown(&mut self, tx: &mut TenantTx, row: Row) -> Result<Option<ListingView>, No> {
        let place = row.place();
        let audience = self.place(tx, place).await?;
        let Some(audience) = audience.filter(|audience| self.lists(place, *audience, &row.says.0))
        else {
            return Ok(None);
        };
        let Some((by, trusted)) = self.maker(tx, (place, audience), row.made_by).await? else {
            return Ok(None);
        };
        let asked = Question::SeeListing {
            by,
            audience: Policy::audience_within(self.who, audience),
        };
        let policy = self.policies.get(&place);
        let may = policy.is_some_and(|policy| policy.decide(self.who, asked) == Decision::Allow);
        let (group, free, waiting, turn) =
            (row.group_shown(), row.free(), row.waiting(), row.turn());
        let standby = row.standby();
        let plays = row.made_by == self.me || row.seat == Some(SeatState::Playing) || row.stands_by;
        let Some(called) = row.called.filter(|_| may) else {
            return Ok(None);
        };
        let opens = |page: &String| {
            let who = (self.who, audience);
            policy.is_some_and(|policy| hosts::opens(self.state, policy, who, page))
        };
        let page_opens = row
            .says
            .0
            .cost
            .as_ref()
            .is_some_and(|cost| opens(&cost.page));
        let stream_opens = row.says.0.stream.as_ref().is_some_and(opens);
        Ok(Some(ListingView {
            id: row.id,
            starts_at: row.starts_at,
            says: row.says.0,
            page_opens,
            stream_opens,
            live: row.live,
            featured: row.featured,
            features: self.features.contains(&place),
            by: called,
            kudos: kudos::shown(&row.kudos),
            trusted,
            follows: row.follows.0,
            space: row.space_name,
            group,
            audience,
            mine: row.made_by == self.me,
            free,
            waiting,
            standby,
            way: row.way,
            // Someone who turned an invitation down is like anyone else.
            seat: row.seat.filter(|seat| *seat != SeatState::Declined),
            turn,
            until: row.until,
            stands_by: row.stands_by,
            still_coming: row.still_coming,
            late_to_leave: row.late_to_leave,
            late_hours: row.late_hours,
            regular: row.regular,
            weeks: row.weeks.and_then(|weeks| u8::try_from(weeks).ok()),
            answer_by: row.answer_by.filter(|_| row.still_coming == Some(false)),
            called: row.known_as,
            room: row.room.filter(|_| plays),
            address: row.address.filter(|_| plays),
        }))
    }
}

/// `GET /api/listings/{listing}`.
async fn listing(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<ListingView>, No> {
    let mut tx = begin(&state).await?;
    let gone = No(SpaceRefused::NotFound);
    let row = store::one(&mut tx, &state.tenant.id, me, id)
        .await?
        .ok_or(gone)?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    looking.shown(&mut tx, row).await?.map(Json).ok_or(gone)
}

/// These listings, as far as they may be shown to someone.
pub(crate) async fn shown_to(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, ListingView>, No> {
    let mut shown = BTreeMap::new();
    let ids: BTreeSet<&Uuid> = ids.iter().collect();
    if ids.is_empty() {
        return Ok(shown);
    }
    let mut looking = Looking::new(state, tx, me).await?;
    for id in ids {
        if let Some(row) = store::one(tx, &state.tenant.id, me, *id).await?
            && let Some(view) = looking.shown(tx, row).await?
        {
            shown.insert(*id, view);
        }
    }
    Ok(shown)
}

/// A listed game played online, for someone who has a part in it.
pub(crate) struct Game {
    /// Where it is.
    pub(crate) place: Place,
    /// Whether they run it.
    pub(crate) mine: bool,
    /// When it starts, in seconds since 1970.
    pub(crate) starts_at: i64,
    /// The game, by its id.
    pub(crate) plays: String,
    /// Whether it has a Narrator.
    pub(crate) narrated: bool,
    /// Its room, once that's open.
    pub(crate) room: Option<String>,
}

/// A listed game someone runs, has a seat in or stands by for, unless it's in person or they couldn't be shown it now.
pub(crate) async fn game_of(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    id: Uuid,
) -> Result<Option<Game>, No> {
    let Some(row) = store::one(tx, &state.tenant.id, me, id).await? else {
        return Ok(None);
    };
    let place = row.place();
    let shown = Looking::new(state, tx, me).await?.shown(tx, row).await?;
    let plays =
        |view: &ListingView| view.mine || view.seat == Some(SeatState::Playing) || view.stands_by;
    let shown = shown.filter(|view| view.says.area.is_none() && plays(view));
    Ok(shown.map(|view| Game {
        place,
        mine: view.mine,
        starts_at: view.starts_at,
        plays: view.says.game,
        narrated: view.says.narrated,
        room: view.room,
    }))
}

/// An address, tidied, if the game's in person. It's only for those who play, so it can have numbers in it.
fn address(given: &Listing) -> Result<Option<String>, No> {
    let address = given.address.as_deref().map(tidy);
    let Some(address) = address.filter(|address| !address.is_empty()) else {
        return Ok(None);
    };
    let fits = address.chars().count() <= MAX_ADDRESS && showable(&address);
    (fits && given.says.area.is_some())
        .then_some(Some(address))
        .ok_or(No(SpaceRefused::BadAddress))
}

/// `POST /api/spaces/{space}/listings`.
async fn make_in_space(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(given): Json<Listing>,
) -> Result<(StatusCode, Json<Listed>), No> {
    make(&state, me, Place::Space(SpaceId(space)), given).await
}

/// `POST /api/groups/{group}/listings`.
async fn make_in_group(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(given): Json<Listing>,
) -> Result<(StatusCode, Json<Listed>), No> {
    make(&state, me, Place::Group(GroupId(group)), given).await
}

async fn make(
    state: &AppState,
    me: Uuid,
    place: Place,
    given: Listing,
) -> Result<(StatusCode, Json<Listed>), No> {
    let mut tx = begin(state).await?;
    let said = may_say(state, &mut tx, me, place, &given).await?;
    let id = make_in(
        state,
        &mut tx,
        (place, me),
        (given.starts_at, given.template),
        said,
    )
    .await?;
    if let Some(repeats) = &given.repeats {
        series::start(&mut tx, &state.tenant.id, id, repeats).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Listed { id })))
}

/// Lists a game that someone may list in a place, unless they have as many waiting as they can.
async fn make_in(
    state: &AppState,
    tx: &mut TenantTx,
    (place, by): (Place, Uuid),
    (starts_at, template): (i64, Option<Uuid>),
    (says, address): (Saying, Option<String>),
) -> Result<Uuid, No> {
    let tenant = &state.tenant.id;
    let theirs = access(tx, tenant, by, place).await?;
    let trusted = theirs.is_some_and(|access| access.trusted());
    let (most, why) = if trusted || !records::is_new(tx, tenant, by).await? {
        (MOST_WAITING, SpaceRefused::TooManyListings)
    } else {
        (MOST_WAITING_NEW, SpaceRefused::NewToListing)
    };
    let listing = (starts_at, &says, address.as_deref(), template);
    let made = store::make(tx, tenant, (place, by), listing, most).await?;
    made.ok_or(No(why))
}

/// `POST /api/listings/{listing}`: changes one, for whoever made it.
async fn change(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(given): Json<Listing>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let whose = store::whose(&mut tx, tenant, id).await?;
    let (place, ..) = whose.filter(|(_, by, _)| *by == me).ok_or(gone)?;
    let (says, address) = may_say(&state, &mut tx, me, place, &given).await?;
    let taken = seats::taken(&mut tx, tenant, id).await?;
    if i64::from(says.seats) < taken {
        return Err(No(SpaceRefused::SeatsTaken));
    }
    // Whoever has a seat took it at the price there was.
    let was = store::price(&mut tx, tenant, id).await?;
    let price = says.cost.as_ref().map(|cost| &cost.price);
    if taken > 0 && price.is_some() && price != was.as_ref() {
        return Err(No(SpaceRefused::PriceSet));
    }
    // And knowing whether strangers would watch.
    if taken > 0 && says.stream.is_some() && !store::is_streamed(&mut tx, tenant, id).await? {
        return Err(No(SpaceRefused::StreamSet));
    }
    let moves = store::starts_at(&mut tx, tenant, id).await? != Some(given.starts_at);
    let listing = (given.starts_at, &says, address.as_deref());
    if !store::change(&mut tx, tenant, id, listing).await? {
        return Err(gone);
    }
    if moves {
        news::moved(&mut tx, tenant, id).await?;
    }
    if given.later {
        series::follow(&mut tx, tenant, id, moves).await?;
    }
    // It may have more seats now.
    seats::move_up(&state, &mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a listing is to say, tidied, and its address, if someone may say it in a place.
async fn may_say(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    place: Place,
    given: &Listing,
) -> Result<(Saying, Option<String>), No> {
    let tenant = &state.tenant.id;
    allowed(state, tx, me, place, Permission::RunGames).await?;
    if !store::lists_games(tx, tenant, place).await? {
        return Err(No(SpaceRefused::ListsNoGames));
    }
    let policy = state.rules.read_in(place).await?;
    let audience = audience_in(&policy).ok_or(No(SpaceRefused::BadAudience))?;
    let who = person(tx, tenant, me).await?;
    let who = who.ok_or(No(SpaceRefused::SignedOut))?;
    let asked = Question::ListGame {
        audience: Policy::audience_within(who, audience),
    };
    match policy.decide(who, asked) {
        Decision::Allow => {}
        Decision::Refuse(Refusal::Rule { rule, .. }) => {
            return Err(No(match rule {
                Rule::Banned => SpaceRefused::Banned,
                Rule::MinorListings => SpaceRefused::Under18,
                Rule::ListingWait => SpaceRefused::NewAccount,
                _ => SpaceRefused::KeptOut,
            }));
        }
        Decision::Refuse(Refusal::Private) | Decision::Safer(_) => {
            return Err(No(SpaceRefused::KeptOut));
        }
    }
    if !may_meet(audience, &given.says) {
        return Err(No(SpaceRefused::InPersonForAdults));
    }
    let now = db::now(tx).await?;
    let mut says = fits(given, now).ok_or(No(SpaceRefused::BadListing))?;
    if let Some(given) = &says.area {
        says.area = Some(area(given).ok_or(No(SpaceRefused::BadArea))?);
    }
    let space = space_of(tx, tenant, place).await?;
    if !is_playable(state, space, audience, &says.game).await? {
        return Err(No(SpaceRefused::BadListing));
    }
    if let Some(given) = &says.cost {
        if who.age.band != AgeBand::Adult {
            return Err(No(SpaceRefused::Under18));
        }
        if !policy.lists_paid(audience) {
            return Err(No(SpaceRefused::NoPaidGames));
        }
        if !may_be_sold(state, space, &says.game).await? {
            return Err(No(SpaceRefused::NotForSale));
        }
        says.cost = Some(cost(given).ok_or(No(SpaceRefused::BadCost))?);
    }
    if let Some(given) = &says.stream {
        if !policy.lists_streams(audience) {
            return Err(No(SpaceRefused::NoStreams));
        }
        let page = given.trim();
        if !hosts::is_link(page) {
            return Err(No(SpaceRefused::BadStream));
        }
        says.stream = Some(page.to_owned());
    }
    says.title = check_place_name(state, tx, &policy, audience, &says.title).await?;
    let address = address(given)?;
    may_write(
        state,
        &policy,
        audience,
        words_of(&says).chain(address.as_deref()),
    )?;
    Ok((says, address))
}

/// What a listing says in someone's own words, besides its title.
fn words_of(says: &Saying) -> impl Iterator<Item = &str> {
    let questions = says.questions.iter().map(String::as_str);
    [says.about.as_str()]
        .into_iter()
        .chain(says.area.as_deref())
        .chain(says.stream.as_deref())
        .chain(
            says.cost
                .iter()
                .flat_map(|cost| [cost.price.as_str(), cost.page.as_str()]),
        )
        .chain(questions)
}

/// Refuses words this audience isn't to be shown.
fn may_write<'a>(
    state: &AppState,
    policy: &Policy,
    audience: Audience,
    mut words: impl Iterator<Item = &'a str>,
) -> Result<(), No> {
    let rules = policy.name_rules(audience);
    if words.all(|words| state.names.text(words, rules) == Verdict::Allow) {
        Ok(())
    } else {
        Err(No(SpaceRefused::NameBlocked))
    }
}

/// What a listing says with its words tidied, or `None` if it can't say that. Its title is checked as a name.
fn fits(given: &Listing, now: i64) -> Option<Saying> {
    let mut says = given.says.clone();
    says.about = tidy(&says.about);
    says.questions = says.questions.iter().map(|asks| tidy(asks)).collect();
    let mut seen = BTreeSet::new();
    says.questions
        .retain(|asks| !asks.is_empty() && seen.insert(asks.clone()));
    let soon = given.starts_at > now && given.starts_at <= now + DAYS_AHEAD * 24 * 60 * 60;
    let sized = (5..=LONGEST).contains(&says.minutes)
        && (2..=MOST_SEATS).contains(&says.seats)
        && says.standby <= MOST_STANDBY;
    let told =
        says.about.chars().count() <= MAX_ABOUT && (says.about.is_empty() || showable(&says.about));
    let asked = |asks: &String| asks.chars().count() <= MAX_QUESTION && showable(asks);
    let asks = says.questions.len() <= MOST_QUESTIONS && says.questions.iter().all(asked);
    let tag = |part: &str| {
        (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric())
    };
    let spoken = says.language.len() <= 35 && says.language.split('-').all(tag);
    (soon && sized && told && asks && spoken).then_some(says)
}

/// Whether a game can be played in a space, by people of that audience.
async fn is_playable(
    state: &AppState,
    space: Option<SpaceId>,
    audience: Audience,
    game: &String,
) -> Result<bool, No> {
    let offered = state.games.offered_in(space).await.map_err(unavailable)?;
    let catalog = state.packs.catalog_in(space).await.map_err(unavailable)?;
    let suits = |id| {
        catalog
            .find(id)
            .is_some_and(|g| audience.suits(g.pack().rating))
    };
    Ok(offered.contains(game) && suits(game))
}

/// Whether the licences of a game's pack let someone charge for it.
async fn may_be_sold(state: &AppState, space: Option<SpaceId>, game: &str) -> Result<bool, No> {
    let catalog = state.packs.catalog_in(space).await.map_err(unavailable)?;
    Ok(catalog
        .find(game)
        .is_some_and(|game| check::may_be_sold(game.pack())))
}

/// `POST /api/listings/{listing}/remove`: takes one down, for whoever made it or a moderator there.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let (place, by, title) = store::whose(&mut tx, tenant, id).await?.ok_or(gone)?;
    if by != me {
        let theirs = access(&mut tx, tenant, me, place).await?.ok_or(gone)?;
        if !theirs.may(Permission::Moderate) {
            return Err(gone);
        }
        let role = theirs.acted_as(Permission::Moderate);
        let entry = NewEntry {
            thing: Some(title),
            ..entry(place, me, role, Audited::ListingRemoved, Some(by))
        };
        log(&mut tx, tenant, &entry).await?;
        // Or the next one would be back by itself.
        series::end_of(&mut tx, tenant, id).await?;
    }
    news::taken_down(&mut tx, tenant, id, me).await?;
    store::remove(&mut tx, tenant, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/lists-games`: whether games there can be listed. Turning it off takes them all down.
async fn set_lists_games(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(ListsGames { on }): Json<ListsGames>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let place = Place::Space(SpaceId(space));
    let policy = state.rules.read_in(place).await?;
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    if on && audience_in(&policy).is_none() {
        return Err(No(SpaceRefused::BadAudience));
    }
    if !on {
        news::all_taken_down(&mut tx, tenant, place, me).await?;
        series::end_all(&mut tx, tenant, SpaceId(space)).await?;
    }
    if store::set_lists_games(&mut tx, tenant, SpaceId(space), on).await? {
        let role = access.acted_as(Permission::ChangeSettings);
        let entry = NewEntry {
            after: Some(serde_json::json!({ "lists_games": on })),
            ..entry(place, me, role, Audited::ListingGamesChanged, None)
        };
        log(&mut tx, tenant, &entry).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/late-hours`: when giving up a seat in a game listed there goes on someone's record.
async fn set_late_hours(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(LateHours { hours }): Json<LateHours>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    if !LATE_HOURS.contains(&hours) {
        return Err(No(SpaceRefused::BadListing));
    }
    if store::set_late_hours(&mut tx, tenant, SpaceId(space), hours).await? {
        let role = access.acted_as(Permission::ChangeSettings);
        let entry = NewEntry {
            after: Some(serde_json::json!({ "late_hours": hours })),
            ..entry(place, me, role, Audited::ListingGamesChanged, None)
        };
        log(&mut tx, tenant, &entry).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
