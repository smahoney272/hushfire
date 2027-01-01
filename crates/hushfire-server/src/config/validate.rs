//! What a configuration must satisfy before the server starts with it. Every error names its field.

use url::Url;

use crate::moderation::audit::LEAST_DAYS;
use crate::safety::Audience;

use super::rules::{AccountsConfig, OnlineRooms, RoomsConfig, SafetyConfig, SignInMethod};
use super::services::{DatabaseConfig, MailTransport, ValkeyConfig};
use super::{
    ConfigError, ENV_SMTP_URL, ENV_VALKEY_URL, InstanceConfig, PublicConfig, Secret, Theme,
    contrast,
};

impl RoomsConfig {
    fn validate(self) -> Result<(), ConfigError> {
        let invalid = |field: &str, reason: &str| ConfigError::Invalid {
            field: field.to_owned(),
            reason: reason.to_owned(),
        };
        for (field, days) in [
            ("rooms.keep_days", self.keep_days),
            ("rooms.keep_chat_days", self.keep_chat_days),
            ("rooms.keep_minors_games_days", self.keep_minors_games_days),
        ] {
            if !(1..=365).contains(&days) {
                return Err(invalid(field, "must be from 1 to 365"));
            }
        }
        if self.feed && self.online != OnlineRooms::Public {
            let why = "needs rooms.online to be \"public\"";
            return Err(invalid("rooms.feed", why));
        }
        Ok(())
    }
}

impl InstanceConfig {
    /// A limit of none would close the instance, which `rooms.online` and `accounts.methods` are for.
    fn validate_limits(&self) -> Result<(), ConfigError> {
        let limits = &self.limits;
        for (field, most) in [
            ("limits.rooms_an_hour", limits.rooms_an_hour),
            ("limits.joins_an_hour", limits.joins_an_hour),
            ("limits.accounts_a_day", limits.accounts_a_day),
            ("limits.recaps_an_hour", limits.recaps_an_hour),
        ] {
            if most == 0 {
                return Err(ConfigError::Invalid {
                    field: field.to_owned(),
                    reason: "must be at least 1".to_owned(),
                });
            }
        }
        Ok(())
    }

    pub(super) fn validate(&self) -> Result<(), ConfigError> {
        let invalid = |field: &str, reason: &str| ConfigError::Invalid {
            field: field.to_owned(),
            reason: reason.to_owned(),
        };

        self.server.validate()?;
        self.database.validate()?;
        self.valkey.validate()?;
        self.validate_mail()?;
        self.validate_discord()?;
        self.validate_limits()?;

        let PublicConfig {
            identity,
            icons,
            links,
            theme,
            content,
            rooms,
            safety,
            attribution: _,
            accounts,
        } = &self.public;
        accounts.validate(&self.server.public_url)?;
        non_blank(&identity.name, "identity.name")?;
        non_blank(&identity.short_name, "identity.short_name")?;
        non_blank(&identity.description, "identity.description")?;
        if let Some(operator) = &identity.operator {
            non_blank(operator, "identity.operator")?;
        }
        if identity.short_name.chars().count() > 12 {
            return Err(invalid(
                "identity.short_name",
                "must be 12 characters or fewer, to fit under an app icon",
            ));
        }
        let preview = icons
            .social_preview
            .iter()
            .map(|p| ("icons.social_preview", p));
        for (field, asset) in [
            ("icons.favicon", &icons.favicon),
            ("icons.app", &icons.app),
            ("icons.maskable", &icons.maskable),
        ]
        .into_iter()
        .chain(preview)
        {
            if !is_asset(asset) {
                return Err(invalid(
                    field,
                    "must be a path served by the app, such as `instance/icon.svg`, or an https URL",
                ));
            }
        }

        https_url(&links.source_code, "links.source_code")?;
        for (field, url) in [
            ("links.terms", &links.terms),
            ("links.privacy", &links.privacy),
            ("links.community_rules", &links.community_rules),
        ] {
            if let Some(url) = url {
                https_url(url, field)?;
            }
        }
        if let Some(support) = &links.support
            && !matches!(support.scheme(), "https" | "mailto")
        {
            return Err(invalid(
                "links.support",
                "must be an https URL or a mailto: address",
            ));
        }

        validate_theme(theme)?;
        rooms.validate()?;
        safety.validate(*rooms)?;
        if !is_language_tag(&content.default_locale) {
            return Err(invalid(
                "content.default_locale",
                "must be a language tag such as `en` or `pt-BR`",
            ));
        }
        for game in &content.enabled_games {
            if !is_token_name(game) {
                return Err(invalid(
                    "content.enabled_games",
                    "game ids use lowercase letters, digits and hyphens",
                ));
            }
        }
        Ok(())
    }

    fn validate_discord(&self) -> Result<(), ConfigError> {
        if self
            .discord
            .as_ref()
            .is_some_and(|app| app.commands && app.bot.is_none())
        {
            return Err(ConfigError::Invalid {
                field: "discord.commands".to_owned(),
                reason: "needs `discord.bot`, since the commands are the bot's".to_owned(),
            });
        }
        if !self.public.accounts.offers(SignInMethod::Discord) {
            if self.discord.as_ref().is_some_and(|app| app.bot.is_some()) {
                return Err(ConfigError::Invalid {
                    field: "discord.bot".to_owned(),
                    reason: "needs \"discord\" in `accounts.methods`, since that's how the bot knows who someone is"
                        .to_owned(),
                });
            }
            return Ok(());
        }
        let id = &self
            .discord
            .as_ref()
            .ok_or(ConfigError::MissingDiscord)?
            .client_id;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ConfigError::Invalid {
                field: "discord.client_id".to_owned(),
                reason: "is a number, from Discord's developer portal".to_owned(),
            });
        }
        Ok(())
    }

    fn validate_mail(&self) -> Result<(), ConfigError> {
        let Some(mail) = &self.mail else {
            return if self.public.accounts.offers(SignInMethod::Email) {
                Err(ConfigError::MissingMail)
            } else {
                Ok(())
            };
        };
        match &mail.transport {
            MailTransport::Log if !is_this_machine(&self.server.public_url) => {
                Err(ConfigError::Invalid {
                    field: "mail.provider".to_owned(),
                    reason: "\"log\" writes sign-in codes to the server's log, so it's only for \
                             development, at a localhost address. Use \"smtp\""
                        .to_owned(),
                })
            }
            MailTransport::Smtp(url) if !url.expose().starts_with("smtp") => {
                Err(ConfigError::Invalid {
                    field: ENV_SMTP_URL.to_owned(),
                    reason: "must be an smtp:// or smtps:// URL".to_owned(),
                })
            }
            _ => Ok(()),
        }
    }
}

impl AccountsConfig {
    pub(super) fn validate(&self, public_url: &Url) -> Result<(), ConfigError> {
        let invalid = |reason: &str| ConfigError::Invalid {
            field: "accounts.methods".to_owned(),
            reason: reason.to_owned(),
        };
        if self
            .methods
            .iter()
            .enumerate()
            .any(|(i, m)| self.methods[..i].contains(m))
        {
            return Err(invalid("lists a method twice"));
        }
        // A passkey belongs to a domain name, which can never change without losing every passkey.
        if self.offers(SignInMethod::Passkey)
            && !matches!(public_url.host(), Some(url::Host::Domain(_)))
        {
            return Err(invalid(
                "passkeys need `server.public_url` to be a domain name, such as localhost or \
                 play.example.org, not an IP address",
            ));
        }
        Ok(())
    }
}

/// Whether an address is this machine, where development runs.
pub(super) fn is_this_machine(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(name)) => name == "localhost" || name.ends_with(".localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

impl DatabaseConfig {
    pub(super) fn validate(&self) -> Result<(), ConfigError> {
        let invalid = |field: &str, reason: &str| ConfigError::Invalid {
            field: field.to_owned(),
            reason: reason.to_owned(),
        };
        let postgres = |url: &Secret| {
            matches!(
                url.expose().split_once("://"),
                Some(("postgres" | "postgresql", _))
            )
        };
        if !postgres(&self.url) {
            return Err(invalid("database.url", "must be a postgres:// URL"));
        }
        if self
            .migration_url
            .as_ref()
            .is_some_and(|url| !postgres(url))
        {
            return Err(invalid(
                "database.migration_url",
                "must be a postgres:// URL",
            ));
        }
        if self.max_connections == 0 {
            return Err(invalid("database.max_connections", "must be at least 1"));
        }
        if !(LEAST_DAYS..=3650).contains(&self.keep_audit_log_days) {
            return Err(invalid(
                "database.keep_audit_log_days",
                "must be from 365 to 3650",
            ));
        }
        Ok(())
    }
}

impl ValkeyConfig {
    pub(super) fn validate(&self) -> Result<(), ConfigError> {
        let invalid = |reason: &str| ConfigError::Invalid {
            field: ENV_VALKEY_URL.to_owned(),
            reason: reason.to_owned(),
        };
        // Without TLS: the Compose file keeps Valkey on a private network. `rediss://` needs the
        // client's TLS support, which isn't built in yet.
        match self.url.expose().split_once("://") {
            Some(("redis" | "valkey", _)) => Ok(()),
            Some(("rediss" | "valkeys", _)) => Err(invalid(
                "TLS to Valkey isn't supported yet: use redis:// on a private network",
            )),
            _ => Err(invalid("must be a redis:// or valkey:// URL")),
        }
    }
}

impl SafetyConfig {
    pub(super) fn validate(&self, rooms: RoomsConfig) -> Result<(), ConfigError> {
        let invalid = |field: &str, reason: &str| ConfigError::Invalid {
            field: field.to_owned(),
            reason: reason.to_owned(),
        };
        let audiences = &self.audiences;
        if audiences
            .iter()
            .enumerate()
            .any(|(i, a)| audiences[..i].contains(a))
        {
            return Err(invalid("safety.audiences", "lists an audience twice"));
        }
        if audiences.contains(&Audience::TeensOnly) {
            return Err(invalid(
                "safety.audiences",
                "can't have teens-only, which an operator turns on in the app after the safeguarding \
                 checklist",
            ));
        }
        if let Err(reason) = self.settings().check() {
            return Err(invalid("safety.audiences", &reason.to_string()));
        }
        if !audiences.contains(&rooms.audience) {
            return Err(invalid(
                "rooms.audience",
                "must be one of the audiences in safety.audiences",
            ));
        }
        Ok(())
    }
}

fn non_blank(value: &str, field: &str) -> Result<(), ConfigError> {
    if value.trim().is_empty() {
        return Err(ConfigError::Invalid {
            field: field.to_owned(),
            reason: "must not be empty".to_owned(),
        });
    }
    Ok(())
}

impl super::ServerConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        web_url(&self.public_url, "server.public_url")?;
        self.traces
            .as_ref()
            .map_or(Ok(()), |to| web_url(to, "server.traces"))
    }
}

fn web_url(url: &Url, field: &str) -> Result<(), ConfigError> {
    if matches!(url.scheme(), "https" | "http") {
        Ok(())
    } else {
        Err(ConfigError::Invalid {
            field: field.to_owned(),
            reason: "must be an http or https URL".to_owned(),
        })
    }
}

fn https_url(url: &Url, field: &str) -> Result<(), ConfigError> {
    if url.scheme() == "https" {
        Ok(())
    } else {
        Err(ConfigError::Invalid {
            field: field.to_owned(),
            reason: "must be an https URL".to_owned(),
        })
    }
}

fn is_token_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_hex_colour(value: &str) -> bool {
    value
        .strip_prefix('#')
        .is_some_and(|hex| matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A path the web app serves (letters, digits, `.`, `_`, `-` and `/`, with no empty, `.` or `..`
/// segments), or an https URL.
fn validate_theme(theme: &Theme) -> Result<(), ConfigError> {
    for (variant, tokens) in [("night", &theme.night), ("day", &theme.day)] {
        for (token, value) in tokens {
            if !is_hex_colour(value) {
                return Err(ConfigError::Invalid {
                    field: format!("theme.{variant}.{}", token.name()),
                    reason: "must be a #RGB or #RRGGBB colour".to_owned(),
                });
            }
        }
    }
    match contrast::unreadable(theme) {
        Some((field, reason)) => Err(ConfigError::Invalid { field, reason }),
        None => Ok(()),
    }
}

fn is_asset(value: &str) -> bool {
    if let Some(rest) = value.strip_prefix("https://") {
        return Url::parse(value).is_ok() && !rest.is_empty();
    }
    !value.is_empty()
        && value.len() <= 256
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
        && value
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

pub(super) fn is_language_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let language_ok = parts
        .next()
        .is_some_and(|p| (2..=3).contains(&p.len()) && p.chars().all(|c| c.is_ascii_lowercase()));
    language_ok
        && parts.all(|p| (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}
