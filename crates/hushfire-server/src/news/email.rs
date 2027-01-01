//! News by email ([ADR 0132](../../../../docs/adr/0132-news-by-email.md)) or Discord message
//! ([ADR 0160](../../../../docs/adr/0160-news-by-discord-message.md)): who wants which, and when it's sent.
//!
//! Visibility: a message says only what the app would show them at that moment, and goes to their own address or
//! Discord account.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use url::Url;
use uuid::Uuid;

use super::protocol::{NewsByEmail, NewsChoices, NewsItem, NewsKind, NewsWay};
use super::store::{self, Where};
use super::true_still;
use crate::AppState;
use crate::account::manage::notify;
use crate::account::secret::Token;
use crate::db::TenantTx;
use crate::discord::store::account_of;
use crate::discord::{Snowflake, plain};
use crate::mail::{Letter, Why};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, unavailable};

/// `GET /api/news/choices`.
pub(super) async fn choices(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<NewsByEmail>, No> {
    let mut tx = begin(&state).await?;
    let tenant = &state.tenant.id;
    Ok(Json(NewsByEmail {
        sends: state.accounts.mailer.is_some(),
        address: store::address(&mut tx, tenant, me).await?,
        discord: match &state.bot {
            Some(_) => Some(account_of(&mut tx, tenant, me).await?.is_some()),
            None => None,
        },
        refused: store::is_refused(&mut tx, tenant, me).await?,
        choices: store::choices(&mut tx, tenant, me).await?,
    }))
}

/// `POST /api/news/choices`.
pub(super) async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(chosen): Json<NewsChoices>,
) -> Result<StatusCode, No> {
    let sane = |quiet: &super::protocol::QuietHours| {
        quiet.from < 24 && quiet.until < 24 && quiet.from != quiet.until
    };
    if !chosen.quiet.as_ref().is_none_or(sane) {
        return Err(No(SpaceRefused::BadHours));
    }
    if chosen.way == NewsWay::Discord {
        greet(&state, me).await?;
    }
    let key = Token::random().map_err(unavailable)?;
    let mut tx = begin(&state).await?;
    store::choose(&mut tx, &state.tenant.id, me, &chosen, key.expose()).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Writes to someone who has just chosen Discord, unless it's been going there already. That's how we learn whether it can.
async fn greet(state: &AppState, me: Uuid) -> Result<(), No> {
    let closed = No(SpaceRefused::DiscordClosed);
    let bot = state.bot.as_ref().ok_or(No(SpaceRefused::NotFound))?;
    let mut tx = begin(state).await?;
    let tenant = &state.tenant.id;
    let member = account_of(&mut tx, tenant, me).await?.ok_or(closed)?;
    let was = store::choices(&mut tx, tenant, me).await?.way;
    let refused = store::is_refused(&mut tx, tenant, me).await?;
    tx.commit().await?;
    if was == NewsWay::Discord && !refused {
        return Ok(());
    }
    let name = plain(&state.tenant.settings.identity.name);
    let hello = format!(
        "Your news from {name} will come here. You chose this in the app, and can change it there."
    );
    match bot.tell(&member, &hello).await {
        Ok(()) => Ok(()),
        Err(error) if error.is_forbidden() => Err(closed),
        Err(error) => Err(unavailable(error)),
    }
}

/// `POST /api/news/stop/{key}`: stops someone's emails, for whoever has one of them. It says the same whether or not
/// there's such a key.
pub(super) async fn stop(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<StatusCode, No> {
    if let Some(key) = Token::parse(&key) {
        let mut tx = begin(&state).await?;
        store::stop(&mut tx, &state.tenant.id, key.expose()).await?;
        tx.commit().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Sends everyone what's due.
///
/// # Errors
///
/// Returns an error if the database fails. A message that can't be sent is only logged.
pub async fn send_news(state: &AppState) -> Result<(), No> {
    let ways = (state.accounts.mailer.is_some(), state.bot.is_some());
    let Some(site) = state
        .accounts
        .site
        .as_ref()
        .filter(|_| ways != (false, false))
    else {
        return Ok(());
    };
    let mut tx = begin(state).await?;
    let due = store::to_send(&mut tx, &state.tenant.id, ways).await?;
    drop(tx);
    for account in due {
        let mut tx = begin(state).await?;
        let made = due_to(state, &mut tx, site, account).await?;
        // It's written down first: missing one is better than sending it again and again.
        tx.commit().await?;
        match made {
            None => {}
            Some((Where::Email(address), news)) => {
                notify(state, &[address], &news.letter()).await;
            }
            Some((Where::Discord(member), news)) => tell(state, account, &member, &news).await?,
        }
    }
    Ok(())
}

/// Sends someone's news by Discord message.
async fn tell(state: &AppState, account: Uuid, member: &Snowflake, news: &News) -> Result<(), No> {
    let Some(bot) = &state.bot else {
        return Ok(());
    };
    match bot.tell(member, &news.message()).await {
        Ok(()) => {}
        // They've left every server the bot is on, or don't take messages from its members any more.
        Err(error) if error.is_forbidden() => {
            let mut tx = begin(state).await?;
            store::refuse(&mut tx, &state.tenant.id, account).await?;
            tx.commit().await?;
        }
        Err(error) => tracing::warn!(%error, "could not send news by Discord message"),
    }
    Ok(())
}

/// The most things a Discord message says, which keeps it within what Discord takes.
const MOST_SAID: usize = 5;

/// What someone's sent, however it goes.
struct News {
    /// Each thing that happened, in a few words and then in full.
    said: Vec<(String, String)>,
    /// What it's all called, if there are several.
    subject: String,
    /// Whether the link is to a game.
    is_game: bool,
    link: Url,
    /// The page that stops them, and the address that does it at once.
    stops: (Url, Url),
}

impl News {
    fn letter(&self) -> Letter {
        let letter = if let [(subject, about)] = self.said.as_slice() {
            let lead = if self.is_game {
                "See the game"
            } else {
                "See your news"
            };
            Letter::new(subject, Why::Chose)
                .says(about)
                .link(lead, lead, self.link.clone())
        } else {
            let letter = Letter::new(&self.subject, Why::Chose);
            self.said
                .iter()
                .fold(letter, |letter, (what, about)| {
                    letter.says(format!("{what}\n{about}"))
                })
                .link("See them all", "See your news", self.link.clone())
        };
        let (page, at_once) = self.stops.clone();
        letter.stops(page, at_once)
    }

    fn message(&self) -> String {
        let said = self.said.iter().take(MOST_SAID);
        let said = said.map(|(what, about)| format!("**{}**\n{}", plain(what), plain(about)));
        let mut parts: Vec<String> = said.collect();
        let more = self.said.len().saturating_sub(MOST_SAID);
        if more > 0 {
            parts.push(format!("And {more} more."));
        }
        parts.push(format!(
            "See it: <{}>\nStop these messages: <{}>",
            self.link, self.stops.0
        ));
        parts.join("\n\n")
    }
}

/// What someone's due, noted as sent, and where it goes. It's nothing if none of it is true any more.
async fn due_to(
    state: &AppState,
    tx: &mut TenantTx,
    site: &Url,
    account: Uuid,
) -> Result<Option<(Where, News)>, No> {
    let tenant = &state.tenant.id;
    let Some(sending) = store::sending(tx, tenant, account).await? else {
        return Ok(None);
    };
    let rows = store::due(tx, tenant, account).await?;
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let items = true_still(state, tx, account, rows).await?;
    store::mailed(tx, tenant, account, (&ids, !items.is_empty())).await?;
    if items.is_empty() {
        return Ok(None);
    }
    let mut said = Vec::new();
    for item in &items {
        said.push(says(tx, item, &sending.zone).await?);
    }
    let game = match items.as_slice() {
        [item] => item.game.as_ref().map(|game| game.id),
        _ => None,
    };
    let mut link = site.clone();
    link.set_path(&game.map_or("/news".to_owned(), |id| format!("/games/{id}")));
    let mut page = site.clone();
    page.set_path("/news/email");
    page.set_fragment(Some(&sending.stop_key));
    let mut at_once = site.clone();
    at_once.set_path(&format!("/api/news/stop/{}", sending.stop_key));
    let news = News {
        said,
        subject: format!("Your news on {}", state.tenant.settings.identity.name),
        is_game: game.is_some(),
        link,
        stops: (page, at_once),
    };
    Ok(Some((sending.to, news)))
}

/// What a message says happened, in a few words and then in full.
async fn says(
    tx: &mut TenantTx,
    item: &NewsItem,
    zone: &str,
) -> Result<(String, String), sqlx::Error> {
    let game = item.game.as_ref();
    let title = game.map_or(item.title.as_deref(), |game| Some(&game.says.title));
    let title = title.unwrap_or_default();
    let by = game.map_or_default(|game| game.by.as_str());
    let at = game.map_or(item.starts_at, |game| Some(game.starts_at));
    let when = store::clock(tx, at, zone).await?;
    let until = store::clock(tx, game.and_then(|game| game.until), zone).await?;
    let starts = format!("It starts on {when}.");
    Ok(match item.kind {
        NewsKind::Offered => (
            format!("A chair is kept for you in {title}"),
            format!("Take it by {until}, or it goes to someone else. {starts}"),
        ),
        NewsKind::Invited => (format!("{by} invited you to {title}"), starts),
        NewsKind::Accepted => (
            format!("You have a chair in {title}"),
            format!("{by} said yes. {starts}"),
        ),
        NewsKind::Waitlisted => (
            format!("You're waiting for a chair in {title}"),
            format!("{by} said yes, but every chair is taken. {starts}"),
        ),
        NewsKind::Refused => (
            format!("An answer about {title}"),
            format!("{by} said no, so you don't have a chair."),
        ),
        NewsKind::Missed => (
            format!("You don't have your chair in {title} any more"),
            "You didn't say in time that you wanted it.".to_owned(),
        ),
        NewsKind::Asked => (
            format!("Someone is asking for a chair in {title}"),
            match item.asking {
                1 => "One person is waiting for your answer.".to_owned(),
                count => format!("{count} people are waiting for your answer."),
            },
        ),
        NewsKind::Check => (
            format!("Are you still coming to {title}?"),
            format!("Say so on the game's page. {starts}"),
        ),
        NewsKind::Soon => (format!("{title} starts soon"), starts),
        NewsKind::Moved => (
            format!("{title} starts at a different time"),
            format!("It starts on {when} now."),
        ),
        NewsKind::Listed | NewsKind::Found => {
            let place = game.map_or_default(|game| game.space.as_str());
            let why = if item.kind == NewsKind::Listed {
                "You follow its games."
            } else {
                "It fits a search you saved."
            };
            (
                format!("A new game: {title}"),
                format!("{by} runs it, in {place}. {starts} {why}"),
            )
        }
        NewsKind::Befriend => (
            format!("{title} asks to be your friend"),
            "You can say yes or no in the app. They aren't told if you say no.".to_owned(),
        ),
        NewsKind::Befriended => (
            format!("{title} is your friend now"),
            "They said yes.".to_owned(),
        ),
        NewsKind::Messaged => (
            format!("{title} sent you a message"),
            "You can read it in the app.".to_owned(),
        ),
        NewsKind::TeamWrote => (
            format!("The moderators of {title} sent you a message"),
            "You can read it and answer in the app.".to_owned(),
        ),
        NewsKind::TeamAnswered => (
            format!("{title} answered the moderators"),
            "You can read it in the app. The other moderators can too.".to_owned(),
        ),
        NewsKind::Removed => (
            format!("{title} was taken down"),
            format!("It isn't being played. It was to start on {when}."),
        ),
    })
}
