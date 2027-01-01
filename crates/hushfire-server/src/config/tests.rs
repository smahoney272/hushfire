//! Tests of loading and checking a configuration.

use super::file::default_listen;
use super::*;
use crate::limits::Limits;
use crate::names::Verdict;
use crate::safety::NameRules;
use crate::safety::{Audience, MinimumAge, Preset, SafetySettings};

const EXAMPLE: &str = include_str!("../../../../deploy/instance.example.toml");
const DB: &str = "postgres://hushfire:secret-password@db/hushfire";
const VALKEY: &str = "redis://:valkey-password@valkey:6379";

/// The two URLs every instance needs, from the environment.
fn env_with_services(key: &str) -> Option<String> {
    match key {
        ENV_DATABASE_URL => Some(DB.to_owned()),
        ENV_VALKEY_URL => Some(VALKEY.to_owned()),
        ENV_SMTP_URL => Some("smtps://lantern:never-public@mail.example.org".to_owned()),
        ENV_DISCORD_CLIENT_SECRET => Some("discord-secret".to_owned()),
        ENV_DISCORD_BOT_TOKEN => Some("bot-token".to_owned()),
        ENV_LIVEKIT_API_SECRET => Some("voice-secret".to_owned()),
        _ => None,
    }
}

fn minimal(extra: &str) -> String {
    format!(
        r#"
version = 1
[server]
public_url = "https://play.example.org"
[identity]
name = "Example Games"
short_name = "Example"
description = "Games night."
[links]
source_code = "https://example.org/source"
{extra}
"#
    )
}

#[test]
fn the_file_cant_say_which_packs_to_fetch() {
    let file = minimal("[content]\ndefault_locale = \"en\"\npacks = []");
    let refused = InstanceConfig::from_toml(&file, env_with_services).unwrap_err();
    assert!(refused.to_string().contains("packs"), "{refused}");
}

fn invalid_field(result: Result<InstanceConfig, ConfigError>) -> String {
    match result {
        Err(ConfigError::Invalid { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

#[test]
fn the_shipped_example_is_valid() {
    let config = InstanceConfig::from_toml(EXAMPLE, env_with_services).unwrap();
    assert_eq!(config.database.url.expose(), DB);
    assert_eq!(config.valkey.url.expose(), VALKEY);
    assert_eq!(config.public.content.default_locale, "en");
}

#[test]
fn a_minimal_file_gets_defaults() {
    let config = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    assert_eq!(config.server.listen, default_listen());
    assert_eq!(config.database.max_connections, DEFAULT_MAX_CONNECTIONS);
    assert_eq!(config.database.migrations, MigrationMode::OnStartup);
    assert_eq!(config.public.attribution.show, AttributionDisplay::Shown);
    assert_eq!(config.public.content.enabled_games, Vec::<String>::new());
    assert_eq!(config.public.rooms.audience, Audience::Mixed);
    assert_eq!(config.public.safety.minimum_age, MinimumAge::Thirteen);
    assert_eq!(
        config.public.safety.audiences,
        [Audience::Mixed, Audience::AdultsOnly]
    );
}

#[test]
fn safety_rules_can_be_stricter_or_looser_but_never_below_13() {
    let adults = "[safety]\nminimum_age = 18\naudiences = [\"adults-only\"]\n\
                  [rooms]\naudience = \"adults-only\"";
    let config = InstanceConfig::from_toml(&minimal(adults), env_with_services).unwrap();
    assert_eq!(config.public.safety.minimum_age, MinimumAge::Eighteen);
    let at_16 = "[safety]\nminimum_age = 16";
    InstanceConfig::from_toml(&minimal(at_16), env_with_services).unwrap();
    for young in ["0", "12", "14", "-1", "\"13\""] {
        let text = minimal(&format!("[safety]\nminimum_age = {young}"));
        assert!(
            matches!(
                InstanceConfig::from_toml(&text, env_with_services),
                Err(ConfigError::Parse(_))
            ),
            "{young}"
        );
    }
}

#[test]
fn the_audit_log_is_kept_for_at_least_a_year() {
    let keep = |days: u16| {
        let text = minimal(&format!("[database]\nkeep_audit_log_days = {days}"));
        InstanceConfig::from_toml(&text, env_with_services)
    };
    assert_eq!(keep(365).unwrap().database.keep_audit_log_days, 365);
    for days in [0, 364, 3651] {
        assert_eq!(invalid_field(keep(days)), "database.keep_audit_log_days");
    }
    let usual = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    assert_eq!(usual.database.keep_audit_log_days, 730);
}

#[test]
fn what_an_operator_hasnt_said_is_named() {
    let public = |text: &str| {
        InstanceConfig::from_toml(text, env_with_services)
            .unwrap()
            .public
    };
    let expected = [
        "identity.operator",
        "links.terms",
        "links.privacy",
        "links.community_rules",
        "links.support",
    ];
    assert_eq!(public(&minimal("")).missing(), expected);
    let complete = include_str!("../../fixtures/instance/complete.toml");
    let smtp = |name: &str| match name {
        ENV_SMTP_URL => Some("smtps://u:p@mail.example.org".to_owned()),
        name => env_with_services(name),
    };
    let complete = InstanceConfig::from_toml(complete, smtp).unwrap();
    assert_eq!(complete.public.missing().len(), 0);
}

#[test]
fn limits_have_defaults_and_none_can_be_zero_or_misspelt() {
    let limits = |section: &str| {
        let text = minimal(&format!("[limits]\n{section}"));
        InstanceConfig::from_toml(&text, env_with_services)
    };
    let usual = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    assert_eq!(usual.limits, Limits::default());
    // One that's changed leaves the others as they were.
    let own = limits("joins_an_hour = 900").unwrap();
    let expected = Limits {
        joins_an_hour: 900,
        ..Limits::default()
    };
    assert_eq!(own.limits, expected);
    for field in [
        "rooms_an_hour",
        "joins_an_hour",
        "accounts_a_day",
        "recaps_an_hour",
    ] {
        let field_name = format!("limits.{field}");
        assert_eq!(invalid_field(limits(&format!("{field} = 0"))), field_name);
    }
    assert!(matches!(limits("rooms = 5"), Err(ConfigError::Parse(_))));
    // Browsers aren't told, so nobody learns how close they can go.
    let public = serde_json::to_string(&own.public).unwrap();
    assert!(!public.contains("limits") && !public.contains("900"));
}

#[test]
fn an_instance_has_its_own_words_and_mistakes_in_them_surface() {
    let names = |section: &str| {
        let text = minimal(&format!("[names]\n{section}"));
        InstanceConfig::from_toml(&text, env_with_services)
    };
    let own = names("languages = [\"en\"]\nblock = [\"tapioca\"]").unwrap();
    let usual = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    let check = |c: &InstanceConfig| c.names.name("T4pioca", NameRules::Standard, false);
    assert_eq!(check(&own), Verdict::Block);
    assert_eq!(check(&usual), Verdict::Allow);
    // Browsers are sent only this part.
    let public = serde_json::to_string(&own.public).unwrap();
    assert!(!public.contains("tapioca"));
    for wrong in ["languages = [\"xx\"]", "flag = [\"two words\"]"] {
        assert_eq!(invalid_field(names(wrong)), "names", "{wrong}");
    }
    assert!(matches!(names("blocked = []"), Err(ConfigError::Parse(_))));
}

#[test]
fn a_preset_fills_in_what_the_file_leaves_out() {
    let settings = |safety: &str| {
        let text = minimal(&format!("[safety]\n{safety}"));
        let config = InstanceConfig::from_toml(&text, env_with_services).unwrap();
        config.public.safety.settings()
    };
    assert_eq!(settings(""), Preset::Flagship.settings());
    let strict = Preset::StrictForMinors.settings();
    assert_eq!(settings("preset = \"strict-for-minors\""), strict);
    let at_16 = settings("preset = \"strict-for-minors\"\nminimum_age = 16");
    let expected = SafetySettings {
        minimum_age: MinimumAge::Sixteen,
        ..strict
    };
    assert_eq!(at_16, expected);
}

#[test]
fn audiences_are_checked() {
    for (extra, field) in [
        ("[safety]\naudiences = []", "safety.audiences"),
        (
            "[safety]\naudiences = [\"mixed\", \"mixed\"]",
            "safety.audiences",
        ),
        (
            "[safety]\naudiences = [\"mixed\", \"teens-only\"]",
            "safety.audiences",
        ),
        ("[safety]\nminimum_age = 18", "safety.audiences"),
        ("[safety]\naudiences = [\"adults-only\"]", "rooms.audience"),
        (
            "[safety]\naudiences = [\"mixed\"]\n[rooms]\naudience = \"adults-only\"",
            "rooms.audience",
        ),
    ] {
        let result = InstanceConfig::from_toml(&minimal(extra), env_with_services);
        assert_eq!(invalid_field(result), field, "{extra}");
    }
    let unknown = minimal("[rooms]\naudience = \"everyone\"");
    assert!(matches!(
        InstanceConfig::from_toml(&unknown, env_with_services),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn other_versions_are_refused_before_the_schema_is_checked() {
    let text = minimal("").replace("version = 1", "version = 2") + "\nsomething_new = true\n";
    assert!(matches!(
        InstanceConfig::from_toml(&text, env_with_services),
        Err(ConfigError::UnsupportedVersion { found: 2 })
    ));
}

#[test]
fn unknown_fields_are_refused_so_typos_surface() {
    let text = minimal("[attribution]\nshwo = \"hidden\"");
    assert!(matches!(
        InstanceConfig::from_toml(&text, env_with_services),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn the_source_link_is_required() {
    let text = minimal("").replace("source_code = \"https://example.org/source\"", "");
    assert!(matches!(
        InstanceConfig::from_toml(&text, env_with_services),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn email_sign_in_needs_a_way_to_send_email() {
    let result = InstanceConfig::from_toml(
        &minimal("[accounts]\nmethods = [\"email\"]"),
        env_with_services,
    );
    assert!(
        matches!(result, Err(ConfigError::MissingMail)),
        "{result:?}"
    );

    let smtp = "[mail]\nfrom = \"Games <noreply@example.org>\"\nprovider = \"smtp\"\n\
                [accounts]\nmethods = [\"email\"]";
    let config = InstanceConfig::from_toml(&minimal(smtp), env_with_services).unwrap();
    assert!(matches!(
        config.mail.map(|m| m.transport),
        Some(MailTransport::Smtp(_))
    ));
    let without_url = InstanceConfig::from_toml(&minimal(smtp), |key| match key {
        ENV_SMTP_URL => None,
        other => env_with_services(other),
    });
    assert!(matches!(without_url, Err(ConfigError::MissingSmtpUrl)));
    let not_smtp = InstanceConfig::from_toml(&minimal(smtp), |key| match key {
        ENV_SMTP_URL => Some("https://mail.example.org".to_owned()),
        other => env_with_services(other),
    });
    assert_eq!(invalid_field(not_smtp), ENV_SMTP_URL);
}

#[test]
fn mail_in_the_log_is_only_for_development() {
    let log = "[mail]\nfrom = \"Games <noreply@example.org>\"\nprovider = \"log\"";
    let result = InstanceConfig::from_toml(&minimal(log), env_with_services);
    assert_eq!(invalid_field(result), "mail.provider");
    for local in [
        "http://localhost:8080",
        "http://127.0.0.1:3000",
        "http://play.localhost",
    ] {
        let text = minimal(log).replace("https://play.example.org", local);
        assert!(
            InstanceConfig::from_toml(&text, env_with_services).is_ok(),
            "{local}"
        );
    }
    let bad_from = "[mail]\nfrom = \"not an address\"\nprovider = \"log\"";
    let result = InstanceConfig::from_toml(&minimal(bad_from), env_with_services);
    assert_eq!(invalid_field(result), "mail.from");
}

#[test]
fn accounts_are_off_unless_a_method_is_named() {
    let config = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    assert!(!config.public.accounts.on());
    let twice = "[mail]\nfrom = \"G <n@example.org>\"\nprovider = \"smtp\"\n\
                 [accounts]\nmethods = [\"email\", \"email\"]";
    let result = InstanceConfig::from_toml(&minimal(twice), env_with_services);
    assert_eq!(invalid_field(result), "accounts.methods");
}

#[test]
fn discord_sign_in_needs_an_application_and_its_secret() {
    let methods = "[accounts]\nmethods = [\"discord\"]";
    let result = InstanceConfig::from_toml(&minimal(methods), env_with_services);
    assert!(
        matches!(result, Err(ConfigError::MissingDiscord)),
        "{result:?}"
    );
    let app = format!("[discord]\nclient_id = \"1234567890\"\n{methods}");
    let config = InstanceConfig::from_toml(&minimal(&app), env_with_services).unwrap();
    let discord = config.discord.unwrap();
    assert_eq!(discord.client_id, "1234567890");
    assert_eq!(discord.client_secret.expose(), "discord-secret");
    let no_secret = InstanceConfig::from_toml(&minimal(&app), |key| match key {
        ENV_DISCORD_CLIENT_SECRET => None,
        other => env_with_services(other),
    });
    assert!(matches!(no_secret, Err(ConfigError::MissingDiscordSecret)));
    assert!(discord.bot.is_none());
    let with_bot = app.replace("[accounts]", "bot = true\n[accounts]");
    let config = InstanceConfig::from_toml(&minimal(&with_bot), env_with_services).unwrap();
    assert_eq!(config.discord.unwrap().bot.unwrap().expose(), "bot-token");
    let commands =
        |bot: &str| app.replace("[accounts]", &format!("commands = true\n{bot}[accounts]"));
    let config = InstanceConfig::from_toml(&minimal(&commands("bot = true\n")), env_with_services);
    assert!(config.unwrap().discord.unwrap().commands);
    let result = InstanceConfig::from_toml(&minimal(&commands("")), env_with_services);
    assert_eq!(invalid_field(result), "discord.commands");
    let no_token = InstanceConfig::from_toml(&minimal(&with_bot), |key| match key {
        ENV_DISCORD_BOT_TOKEN => None,
        other => env_with_services(other),
    });
    assert!(matches!(no_token, Err(ConfigError::MissingDiscordBot)));
    // The bot knows who someone is by the Discord account they sign in with.
    let email = with_bot.replace("[\"discord\"]", "[\"passkey\"]");
    let result = InstanceConfig::from_toml(&minimal(&email), env_with_services);
    assert_eq!(invalid_field(result), "discord.bot");
    let bad = app.replace("1234567890", "my-app");
    let result = InstanceConfig::from_toml(&minimal(&bad), env_with_services);
    assert_eq!(invalid_field(result), "discord.client_id");
}

#[test]
fn a_voice_server_needs_a_safe_address_and_a_secret() {
    let voice = |url: &str, more: &str| {
        minimal(&format!(
            "[voice]\nurl = \"{url}\"\napi_key = \"games\"\n{more}"
        ))
    };
    let read = |text: &str| InstanceConfig::from_toml(text, env_with_services);
    assert!(read(&minimal("")).unwrap().voice.is_none());
    let found = read(&voice("wss://voice.example.org", "")).unwrap();
    let found = found.voice.unwrap();
    assert_eq!(found.api_url.as_str(), "https://voice.example.org/");
    assert_eq!(found.api_secret.expose(), "voice-secret");
    let near = read(&voice(
        "wss://voice.example.org",
        "api_url = \"http://livekit:7880\"",
    ))
    .unwrap();
    assert_eq!(near.voice.unwrap().api_url.as_str(), "http://livekit:7880/");
    let here = read(&voice("ws://localhost:7880", "")).unwrap();
    assert_eq!(
        here.voice.unwrap().api_url.as_str(),
        "http://localhost:7880/"
    );
    for (url, more, field) in [
        ("ws://voice.example.org", "", "voice.url"),
        ("https://voice.example.org", "", "voice.url"),
        (
            "wss://voice.example.org",
            "api_url = \"ftp://livekit\"",
            "voice.api_url",
        ),
    ] {
        assert_eq!(invalid_field(read(&voice(url, more))), field);
    }
    let no_secret =
        InstanceConfig::from_toml(&voice("wss://voice.example.org", ""), |key| match key {
            ENV_LIVEKIT_API_SECRET => None,
            other => env_with_services(other),
        });
    assert!(matches!(no_secret, Err(ConfigError::MissingVoiceSecret)));
}

#[test]
fn several_servers_need_an_address_each_and_a_key() {
    const KEY: &str = "0123456789abcdef0123456789abcdef";
    let file = |lines: &str| minimal(&format!("[nodes]\nlisten = \"0.0.0.0:8081\"\n{lines}"));
    let read = |lines: &str, address: Option<&str>, key: Option<&str>| {
        InstanceConfig::from_toml(&file(lines), |name| match name {
            ENV_NODE_ADDRESS => address.map(str::to_owned),
            ENV_NODES_KEY => key.map(str::to_owned),
            other => env_with_services(other),
        })
    };
    let one = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    assert!(one.nodes.is_none());
    let ours = "address = \"http://10.0.0.11:8081\"";
    let nodes = read(ours, None, Some(KEY)).unwrap().nodes.unwrap();
    assert_eq!(nodes.address.as_str(), "http://10.0.0.11:8081/");
    assert_eq!(nodes.key.expose(), KEY);
    // Each server can say its own, with one file for them all.
    let nodes = read(ours, Some("http://games-2:8081"), Some(KEY)).unwrap();
    assert_eq!(
        nodes.nodes.unwrap().address.as_str(),
        "http://games-2:8081/"
    );
    for (lines, address, key, field) in [
        ("", None, KEY, "nodes.address"),
        ("", Some("not an address"), KEY, ENV_NODE_ADDRESS),
        ("address = \"https://games\"", None, KEY, "nodes.address"),
        ("address = \"http://games/x\"", None, KEY, "nodes.address"),
        (ours, None, "short", ENV_NODES_KEY),
        (
            ours,
            None,
            "0123456789abcdef 0123456789abcdef",
            ENV_NODES_KEY,
        ),
    ] {
        assert_eq!(invalid_field(read(lines, address, Some(key))), field);
    }
    let no_key = read(ours, None, None);
    assert!(matches!(no_key, Err(ConfigError::MissingNodesKey)));
}

#[test]
fn passkeys_need_a_domain_name_and_no_mail() {
    let passkeys = "[accounts]\nmethods = [\"passkey\"]";
    let config = InstanceConfig::from_toml(&minimal(passkeys), env_with_services).unwrap();
    assert!(config.public.accounts.offers(SignInMethod::Passkey));
    assert!(config.mail.is_none());
    let at_an_ip = minimal(passkeys).replace("https://play.example.org", "http://127.0.0.1:8080");
    let result = InstanceConfig::from_toml(&at_an_ip, env_with_services);
    assert_eq!(invalid_field(result), "accounts.methods");
}

#[test]
fn a_database_url_is_required() {
    assert!(matches!(
        InstanceConfig::from_toml(&minimal(""), |_| None),
        Err(ConfigError::MissingDatabaseUrl)
    ));
}

#[test]
fn a_valkey_url_is_required() {
    let without_valkey = |key: &str| (key == ENV_DATABASE_URL).then(|| DB.to_owned());
    let result = InstanceConfig::from_toml(&minimal(""), without_valkey);
    assert!(
        matches!(result, Err(ConfigError::MissingValkeyUrl)),
        "{result:?}"
    );
    let message = ConfigError::MissingValkeyUrl.to_string();
    assert!(message.contains(ENV_VALKEY_URL), "{message}");
}

#[test]
fn valkey_is_read_only_from_the_environment() {
    let text = minimal("[valkey]\nurl = \"redis://file:6379\"");
    assert!(matches!(
        InstanceConfig::from_toml(&text, env_with_services),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn valkey_urls_are_plain_redis_or_valkey() {
    for (url, ok) in [
        ("redis://:pw@valkey:6379", true),
        ("valkey://:pw@valkey:6379/0", true),
        ("rediss://:pw@valkey:6380", false),
        ("valkeys://:pw@valkey:6380", false),
        ("postgres://valkey:6379", false),
        ("valkey:6379", false),
    ] {
        let result = InstanceConfig::from_toml(&minimal(""), |key| match key {
            ENV_VALKEY_URL => Some(url.to_owned()),
            _ => env_with_services(key),
        });
        if ok {
            assert!(result.is_ok(), "{url}: {result:?}");
        } else {
            assert_eq!(invalid_field(result), ENV_VALKEY_URL, "{url}");
        }
    }
}

#[test]
fn traces_go_to_a_web_address() {
    let with = |traces: &str| {
        let server = "[server]\n";
        let text = minimal("").replace(server, &format!("{server}traces = \"{traces}\"\n"));
        InstanceConfig::from_toml(&text, env_with_services)
    };
    let to = with("http://collector:4318").unwrap().server.traces;
    assert_eq!(to.unwrap().as_str(), "http://collector:4318/");
    assert_eq!(invalid_field(with("collector:4318")), "server.traces");
}

#[test]
fn the_environment_overrides_the_file() {
    let text = minimal("[database]\nurl = \"postgres://file/db\"");
    let config = InstanceConfig::from_toml(&text, |key| match key {
        ENV_DATABASE_URL => Some("postgres://env/db".to_owned()),
        ENV_LISTEN => Some("127.0.0.1:9000".to_owned()),
        _ => env_with_services(key),
    })
    .unwrap();
    assert_eq!(config.database.url.expose(), "postgres://env/db");
    assert_eq!(config.server.listen, "127.0.0.1:9000".parse().unwrap());

    let only_valkey = |key: &str| (key == ENV_VALKEY_URL).then(|| VALKEY.to_owned());
    let from_file = InstanceConfig::from_toml(&text, only_valkey).unwrap();
    assert_eq!(from_file.database.url.expose(), "postgres://file/db");
}

#[test]
fn the_tenant_is_main_unless_the_file_names_another() {
    let config = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    assert_eq!(config.tenant, TenantId::main());
    let named = minimal("[instance]\ntenant = \"night-owls\"");
    let config = InstanceConfig::from_toml(&named, env_with_services).unwrap();
    assert_eq!(config.tenant.as_str(), "night-owls");
    for bad in ["Night Owls", "", "t:main"] {
        let text = minimal(&format!("[instance]\ntenant = \"{bad}\""));
        assert!(
            matches!(
                InstanceConfig::from_toml(&text, env_with_services),
                Err(ConfigError::Parse(_))
            ),
            "{bad:?}"
        );
    }
}

#[test]
fn migrations_have_a_url_of_their_own() {
    let config = InstanceConfig::from_toml(&minimal(""), env_with_services).unwrap();
    assert!(config.database.migration_url.is_none());
    let text = minimal("[database]\nmigration_url = \"postgres://owner@file/db\"");
    let from_file = InstanceConfig::from_toml(&text, env_with_services).unwrap();
    let url = from_file.database.migration_url.unwrap();
    assert_eq!(url.expose(), "postgres://owner@file/db");
    let from_env = InstanceConfig::from_toml(&text, |key| match key {
        ENV_DATABASE_MIGRATION_URL => Some("postgres://owner@env/db".to_owned()),
        _ => env_with_services(key),
    })
    .unwrap();
    let url = from_env.database.migration_url.unwrap();
    assert_eq!(url.expose(), "postgres://owner@env/db");
    let mysql = minimal("[database]\nmigration_url = \"mysql://owner@file/db\"");
    assert_eq!(
        invalid_field(InstanceConfig::from_toml(&mysql, env_with_services)),
        "database.migration_url"
    );
}

#[test]
fn a_bad_listen_override_names_the_variable() {
    let result = InstanceConfig::from_toml(&minimal(""), |key| match key {
        ENV_LISTEN => Some("not an address".to_owned()),
        _ => env_with_services(key),
    });
    assert_eq!(invalid_field(result), ENV_LISTEN);
}

#[test]
fn invalid_values_name_their_field() {
    let cases = [
        (minimal("").replace("Example Games", " "), "identity.name"),
        (
            minimal("").replace("\"Example\"", "\"Far too long a name\""),
            "identity.short_name",
        ),
        (
            minimal("").replace("https://play", "ftp://play"),
            "server.public_url",
        ),
        (
            minimal("").replace("https://example.org/source", "file:///src"),
            "links.source_code",
        ),
        (
            minimal("").replace("https://example.org/source", "http://example.org/source"),
            "links.source_code",
        ),
        (
            minimal("[theme.night]\nember = \"red; } body { display: none\""),
            "theme.night.ember",
        ),
        (
            minimal("[theme.day]\non-ember = \"#12345\""),
            "theme.day.on-ember",
        ),
        (minimal("[icons]\nfavicon = \"../x.svg\""), "icons.favicon"),
        (minimal("[icons]\napp = \"/abs.svg\""), "icons.app"),
        (
            minimal("[icons]\nmaskable = \"http://example.org/m.svg\""),
            "icons.maskable",
        ),
        (
            minimal("[icons]\nsocial_preview = \"http://example.org/p.png\""),
            "icons.social_preview",
        ),
        (
            minimal("[content]\ndefault_locale = \"English\""),
            "content.default_locale",
        ),
        (
            minimal("[content]\ndefault_locale = \"en\"\nenabled_games = [\"Folk Werewolf\"]"),
            "content.enabled_games",
        ),
        (
            minimal("[packs]\nlicences = [\"MIT OR Apache-2.0\"]"),
            "packs.licences",
        ),
        (
            minimal("[database]\nmax_connections = 0"),
            "database.max_connections",
        ),
    ];
    for (text, field) in cases {
        assert_eq!(
            invalid_field(InstanceConfig::from_toml(&text, env_with_services)),
            field,
            "{text}"
        );
    }
}

#[test]
fn support_may_be_an_email_address() {
    let text = minimal("").replace("[links]", "[links]\nsupport = \"mailto:help@example.org\"");
    InstanceConfig::from_toml(&text, env_with_services).unwrap();
    let bad = minimal("").replace("[links]", "[links]\nsupport = \"ftp://example.org\"");
    assert_eq!(
        invalid_field(InstanceConfig::from_toml(&bad, env_with_services)),
        "links.support"
    );
}

#[test]
fn non_postgres_database_urls_are_refused() {
    let result = InstanceConfig::from_toml(&minimal(""), |key| match key {
        ENV_DATABASE_URL => Some("mysql://db/x".to_owned()),
        _ => env_with_services(key),
    });
    assert_eq!(invalid_field(result), "database.url");
}

#[test]
fn secrets_never_appear_in_debug_output() {
    let config = InstanceConfig::from_toml(EXAMPLE, env_with_services).unwrap();
    let debug = format!("{config:?}");
    assert!(!debug.contains("secret-password"), "{debug}");
    assert!(!debug.contains("valkey-password"), "{debug}");
    assert!(debug.contains("<redacted>"));
}

#[test]
fn the_public_view_holds_no_server_settings() {
    let config = InstanceConfig::from_toml(EXAMPLE, env_with_services).unwrap();
    let json = serde_json::to_string(&config.public).unwrap();
    for hidden in [
        "secret-password",
        "valkey-password",
        "postgres",
        "redis",
        "listen",
        "max_connections",
        "migration_url",
        "tenant",
        "0.0.0.0",
        "noreply",
        "provider",
        "client_id",
        "discord-secret",
        "bot-token",
    ] {
        assert!(
            !json.contains(hidden),
            "public view leaks `{hidden}`: {json}"
        );
    }
}

#[test]
fn locked_tokens_and_unknown_themes_are_refused() {
    for extra in [
        "[theme.night]\nfaction-town = \"#FF0000\"",
        "[theme.dusk]\nember = \"#FF0000\"",
        "[theme]\ndefault = \"dusk\"",
    ] {
        assert!(
            matches!(
                InstanceConfig::from_toml(&minimal(extra), env_with_services),
                Err(ConfigError::Parse(_))
            ),
            "{extra}"
        );
    }
}

#[test]
fn token_names_match_their_serialized_form() {
    for token in ThemeToken::ALL {
        assert_eq!(
            serde_json::to_value(token).unwrap(),
            serde_json::Value::from(token.name())
        );
    }
}

/// The fixtures shared with the web app: see `fixtures/instance/README.md`.
mod shared_fixtures {
    use super::*;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/instance");

    fn public_json(toml: &str) -> serde_json::Value {
        let config = InstanceConfig::from_toml(toml, env_with_services).unwrap();
        serde_json::to_value(&config.public).unwrap()
    }

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(Path::new(FIXTURES).join(name)).unwrap()
    }

    fn expected(name: &str) -> serde_json::Value {
        serde_json::from_str(&fixture(name)).unwrap()
    }

    #[test]
    fn the_example_matches_its_public_form() {
        assert_eq!(public_json(EXAMPLE), expected("example.public.json"));
    }

    #[test]
    fn valid_fixtures_match_their_public_form() {
        for name in ["minimal", "complete", "preset"] {
            assert_eq!(
                public_json(&fixture(&format!("{name}.toml"))),
                expected(&format!("{name}.public.json")),
                "{name}"
            );
        }
    }

    #[test]
    fn the_complete_fixture_sets_every_token_in_both_themes() {
        let config =
            InstanceConfig::from_toml(&fixture("complete.toml"), env_with_services).unwrap();
        let all: Vec<_> = ThemeToken::ALL.into_iter().collect();
        for tokens in [&config.public.theme.night, &config.public.theme.day] {
            assert_eq!(tokens.keys().copied().collect::<Vec<_>>(), all);
        }
    }

    #[test]
    fn invalid_fixtures_are_refused() {
        let mut count = 0;
        for entry in std::fs::read_dir(Path::new(FIXTURES).join("invalid")).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                InstanceConfig::from_toml(&text, env_with_services).is_err(),
                "{} was accepted",
                path.display()
            );
            count += 1;
        }
        assert!(count > 10, "only {count} invalid fixtures found");
    }
}

/// Loads an instance file whose `[copy]` names one file with these words.
fn with_copy(words: &str) -> Result<InstanceConfig, ConfigError> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("instance.toml");
    std::fs::write(&path, minimal("[copy]\nen = \"copy.en.ftl\"")).unwrap();
    std::fs::write(folder.path().join("copy.en.ftl"), words).unwrap();
    InstanceConfig::from_file(&path, env_with_services)
}

#[test]
fn an_instances_own_words_are_read_from_beside_its_file() {
    let words = include_str!("../../../../deploy/copy.example.ftl");
    let config = with_copy(words).unwrap();
    let verdict = |name| config.names.name(name, NameRules::Standard, false);
    assert_eq!(verdict("Game Master Gil"), Verdict::Impersonates);
    assert_eq!(verdict("Gil"), Verdict::Allow);
    with_copy("# Nothing changed.\n").unwrap();
    // The app reads them too, so a file on Windows works.
    with_copy(&words.replace("\r\n", "\n").replace('\n', "\r\n")).unwrap();
}

#[test]
fn words_an_instance_cant_have_are_refused() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/instance/copy/invalid"
    );
    let files: Vec<_> = std::fs::read_dir(folder).unwrap().collect();
    assert!(files.len() > 10);
    for file in files {
        let path = file.unwrap().path();
        let refused = with_copy(&std::fs::read_to_string(&path).unwrap());
        let field = invalid_field(refused);
        assert!(field.starts_with("copy"), "{path:?}: {field}");
    }
}

#[test]
fn a_file_of_words_that_isnt_there_is_an_error() {
    let missing = minimal("[copy]\nen = \"copy.en.ftl\"");
    assert_eq!(
        invalid_field(InstanceConfig::from_toml(&missing, env_with_services)),
        "copy.en"
    );
}
