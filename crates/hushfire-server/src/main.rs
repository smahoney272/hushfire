//! The `hushfire-server` binary: loads configuration from the environment and runs the server or
//! database maintenance commands.

use std::io::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context as _;
use hushfire_server::config::InstanceConfig;
use hushfire_server::moderation::Role;
use hushfire_server::moderation::audit::Mark;
use hushfire_server::traces::Traces;
use hushfire_server::{AppState, logging, metrics};
use tokio::net::TcpListener;
use tracing_subscriber::fmt::writer::BoxMakeWriter;
use tracing_subscriber::util::SubscriberInitExt as _;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Serve,
    Migrate,
    Seed,
    /// Prints a new code to set the instance up with.
    SetupCode,
    /// Checks the audit log, against a fingerprint kept from an earlier check if there is one.
    AuditCheck(Option<Mark>),
    /// Lists the reports waiting for the operator, or shows one with its evidence.
    Reports(Option<Uuid>),
    /// Lists the instance's team, once someone has been given a role in it or taken out.
    Team(Option<(String, Option<Role>)>),
    /// Sends a test message to an address.
    MailTest(String),
}

const COMMANDS: &str =
    "one of: serve, migrate, seed, setup-code, audit-check, reports, team, mail-test";

fn parse_command<I, S>(args: I) -> anyhow::Result<Command>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter();
    let Some(first) = iter.next() else {
        return Ok(Command::Serve);
    };
    let second = iter.next();
    let third = iter.next();
    if first.as_ref() == "team" && iter.next().is_none() {
        return match (second, third) {
            (None, _) => Ok(Command::Team(None)),
            (Some(who), Some(role)) => {
                let role = match role.as_ref() {
                    "operator" => Some(Role::Operator),
                    "moderator" => Some(Role::Moderator),
                    "auditor" => Some(Role::Auditor),
                    "none" => None,
                    other => anyhow::bail!("`{other}` isn't operator, moderator, auditor or none"),
                };
                Ok(Command::Team(Some((who.as_ref().to_owned(), role))))
            }
            (Some(_), None) => {
                anyhow::bail!("expected a role too: operator, moderator, auditor or none")
            }
        };
    }
    if third.is_none() {
        let given = second.as_ref().map(AsRef::as_ref);
        match first.as_ref() {
            "mail-test" => {
                let to = given.context("expected an email address to send a test to")?;
                return Ok(Command::MailTest(to.to_owned()));
            }
            "audit-check" => {
                let kept = given.map(str::parse).transpose()?;
                return Ok(Command::AuditCheck(kept));
            }
            "reports" => {
                let id = given.map(str::parse).transpose().context("a report's id")?;
                return Ok(Command::Reports(id));
            }
            _ => {}
        }
    }
    if second.is_some() {
        anyhow::bail!("unexpected extra argument; expected {COMMANDS}");
    }
    match first.as_ref() {
        "serve" => Ok(Command::Serve),
        "migrate" => Ok(Command::Migrate),
        "seed" => Ok(Command::Seed),
        "setup-code" => Ok(Command::SetupCode),
        other => anyhow::bail!("unknown command `{other}`; expected {COMMANDS}"),
    }
}

/// How many whole hours ago a time in seconds since 1970 was.
fn hours_since(time: i64) -> i64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    now.saturating_sub(time).max(0) / 3600
}

/// Changes the instance's team, if asked to, and prints it.
async fn team(
    config: &InstanceConfig,
    change: Option<&(String, Option<Role>)>,
) -> anyhow::Result<()> {
    let change = change.map(|(who, role)| (who.as_str(), *role));
    let team = hushfire_server::team(config, change)
        .await
        .context("changing the team")?;
    for member in &team {
        let (account, role) = (member.account, &member.role);
        let address = member.address.as_deref().unwrap_or("");
        writeln!(std::io::stdout(), "{account}  {role}  {address}")?;
    }
    tracing::info!(members = team.len(), "team listed");
    Ok(())
}

/// Prints a new code to set the instance up with, if it isn't already.
async fn setup_code(config: &InstanceConfig) -> anyhow::Result<()> {
    let code = hushfire_server::setup_code(config)
        .await
        .context("making a setup code")?;
    if let Some(code) = code {
        writeln!(std::io::stdout(), "{code}")?;
    } else {
        tracing::info!("this instance is set up already, so it needs no code");
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let command = parse_command(std::env::args().skip(1))?;
    // What these print is for reading or keeping, so the log goes elsewhere.
    let log = if matches!(
        command,
        Command::AuditCheck(_) | Command::Reports(_) | Command::SetupCode | Command::Team(_)
    ) {
        BoxMakeWriter::new(std::io::stderr)
    } else {
        BoxMakeWriter::new(std::io::stdout)
    };
    let levels = std::env::var("RUST_LOG").ok();
    let traces = Traces::default();
    logging::subscriber(levels.as_deref(), log, &traces).init();

    let config = InstanceConfig::from_env().context("loading instance configuration")?;

    match command {
        Command::Migrate => {
            hushfire_server::migrate_database(&config)
                .await
                .context("migrating the database")?;
            tracing::info!("database migrated");
        }
        Command::Seed => {
            let report = hushfire_server::seed_database(&config)
                .await
                .context("seeding the database")?;
            tracing::info!(steps = report.steps_applied, "seed complete");
        }
        Command::SetupCode => setup_code(&config).await?,
        Command::AuditCheck(kept) => {
            let checked = hushfire_server::check_audit_log(&config, kept)
                .await
                .context("checking the audit log")?;
            tracing::info!(
                entries = checked.entries,
                cleared = checked.cleared,
                "the audit log is intact"
            );
            if let Some(last) = checked.last {
                writeln!(std::io::stdout(), "{last}").context("writing the fingerprint")?;
            }
        }
        Command::Reports(None) => {
            let listed = hushfire_server::waiting_reports(&config)
                .await
                .context("reading the reports")?;
            for report in &listed {
                let urgent = if report.category.is_urgent() {
                    "URGENT "
                } else {
                    ""
                };
                let hours = hours_since(report.created);
                let (id, category) = (report.id, report.category.as_str());
                writeln!(std::io::stdout(), "{id}  {hours}h ago  {urgent}{category}")?;
            }
            tracing::info!(waiting = listed.len(), "reports listed");
        }
        Command::Reports(Some(id)) => {
            let report = hushfire_server::read_report(&config, id)
                .await
                .context("reading the report")?
                .context("there's no report with that id")?;
            let shown = serde_json::json!({
                "category": report.category,
                "words": report.words,
                "room": report.room.as_ref().map(|(room, _)| room),
                "game": report.room.as_ref().and_then(|(_, game)| *game),
                "evidence": report.evidence,
            });
            writeln!(std::io::stdout(), "{shown:#}")?;
        }
        Command::Team(change) => team(&config, change.as_ref()).await?,
        Command::MailTest(to) => {
            hushfire_server::test_mail(&config, &to)
                .await
                .context("sending a test email")?;
            tracing::info!("the test message was sent: check that it arrived");
        }
        Command::Serve => {
            if let Some(to) = &config.server.traces {
                traces.send(to).context("setting up the traces")?;
                tracing::info!("sending traces");
            }
            let state = hushfire_server::prepare(&config)
                .await
                .context("preparing Valkey and the database")?;
            let listener = TcpListener::bind(config.server.listen)
                .await
                .with_context(|| format!("binding {}", config.server.listen))?;
            serve_metrics(&config, &state).await?;
            tracing::info!(
                address = %config.server.listen,
                public_url = %config.server.public_url,
                version = hushfire_server::VERSION,
                "serving"
            );
            hushfire_server::serve(listener, state, shutdown_signal()).await?;
            tracing::info!("stopped");
        }
    }
    Ok(())
}

/// Serves the metrics beside everything else, if the operator named an address for them.
async fn serve_metrics(config: &InstanceConfig, state: &AppState) -> anyhow::Result<()> {
    let Some(address) = config.server.metrics else {
        return Ok(());
    };
    let listener = TcpListener::bind(address)
        .await
        .with_context(|| format!("binding {address} for the metrics"))?;
    tokio::spawn(metrics::serve_forever(listener, state.clone()));
    tracing::info!(%address, "serving metrics, which nobody else should reach");
    Ok(())
}

/// Resolves on Ctrl-C, or on SIGTERM where there is one (`docker stop` sends it).
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "could not listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "could not listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_defaults_to_serve() {
        let empty: [&str; 0] = [];
        assert_eq!(parse_command(empty).unwrap(), Command::Serve);
    }

    #[test]
    fn known_subcommands_are_parsed() {
        assert_eq!(parse_command(["serve"]).unwrap(), Command::Serve);
        assert_eq!(parse_command(["migrate"]).unwrap(), Command::Migrate);
        assert_eq!(parse_command(["seed"]).unwrap(), Command::Seed);
        assert_eq!(
            parse_command(["audit-check"]).unwrap(),
            Command::AuditCheck(None)
        );
        let kept = Mark {
            entry: 7,
            fingerprint: [1; 32],
        };
        assert_eq!(
            parse_command(["audit-check".to_owned(), kept.to_string()]).unwrap(),
            Command::AuditCheck(Some(kept))
        );
        assert!(parse_command(["audit-check".to_owned(), kept.to_string(), "x".into()]).is_err());
        assert_eq!(parse_command(["reports"]).unwrap(), Command::Reports(None));
        let id = Uuid::from_u128(7);
        assert_eq!(
            parse_command(["reports".to_owned(), id.to_string()]).unwrap(),
            Command::Reports(Some(id))
        );
        assert_eq!(
            parse_command(["mail-test", "ada@example.org"]).unwrap(),
            Command::MailTest("ada@example.org".to_owned())
        );
        assert_eq!(parse_command(["team"]).unwrap(), Command::Team(None));
        for (given, role) in [
            ("operator", Some(Role::Operator)),
            ("moderator", Some(Role::Moderator)),
            ("none", None),
        ] {
            let change = Some(("ada@example.org".to_owned(), role));
            let parsed = parse_command(["team", "ada@example.org", given]).unwrap();
            assert_eq!(parsed, Command::Team(change));
        }
    }

    #[test]
    fn unknown_or_extra_arguments_are_refused() {
        assert!(parse_command(["nope"]).is_err());
        assert!(parse_command(["mail-test"]).is_err());
        assert!(parse_command(["mail-test", "ada@example.org", "x"]).is_err());
        assert!(parse_command(["seed", "extra"]).is_err());
        assert!(parse_command(["audit-check", "not-a-fingerprint"]).is_err());
        assert!(parse_command(["reports", "not-an-id"]).is_err());
        assert!(parse_command(["team", "ada@example.org"]).is_err());
        assert!(parse_command(["team", "ada@example.org", "admin"]).is_err());
        assert!(parse_command(["team", "ada@example.org", "none", "x"]).is_err());
    }
}
