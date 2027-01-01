//! What a release of the app has to be given before it's an instance's: its page, its manifest, and which copies of
//! them its service worker keeps.
//!
//! `apps/web/src/instance/page.ts` does the same to an app built for one instance. The fixtures in
//! `fixtures/webapp` keep the two alike.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::Serialize;
use serde_json::{Value, json};
use url::Url;

use crate::config::{PublicConfig, background};

/// Scripts written from right to left.
const RIGHT_TO_LEFT: [&str; 7] = ["Adlm", "Arab", "Hebr", "Nkoo", "Rohg", "Syrc", "Thaa"];

/// Languages usually written in one of them.
const WRITTEN_SO: [&str; 16] = [
    "ar", "arc", "ckb", "dv", "fa", "he", "ks", "nqo", "ps", "rhg", "sd", "syr", "ug", "ur", "yi",
    "iw",
];

/// The way a language such as `ar` or `pt-BR` is written, as pages say it.
fn direction_of(language: &str) -> &'static str {
    let mut parts = language.split('-');
    let first = parts.next().unwrap_or_default().to_ascii_lowercase();
    let script = parts.find(|part| part.len() == 4);
    let so = script.map_or_else(
        || WRITTEN_SO.contains(&first.as_str()),
        |script| {
            RIGHT_TO_LEFT
                .iter()
                .any(|one| one.eq_ignore_ascii_case(script))
        },
    );
    if so { "rtl" } else { "ltr" }
}

/// Escapes text for an attribute or between tags.
fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '&' | '<' | '>' | '"' | '\'') {
            let _ = write!(safe, "&#{};", u32::from(c));
        } else {
            safe.push(c);
        }
    }
    safe
}

/// An instance's branding, for its app.
#[derive(Debug, Clone, Copy)]
pub(super) struct Brand<'a> {
    pub(super) public: &'a PublicConfig,
    /// Its own words: a Fluent file for each language.
    pub(super) copy: &'a BTreeMap<String, String>,
    pub(super) public_url: &'a Url,
}

/// What the app reads from its page.
#[derive(Serialize)]
struct Data<'a> {
    instance: &'a PublicConfig,
    copy: &'a BTreeMap<String, String>,
}

impl Brand<'_> {
    /// The page with every slot filled.
    pub(super) fn page(&self, html: &str) -> Result<String, serde_json::Error> {
        let data = serde_json::to_string(&Data {
            instance: self.public,
            copy: self.copy,
        })?;
        // Nothing in it can end the element it's in.
        let data = data.replace('<', "\\u003c");
        let identity = &self.public.identity;
        let favicon = &self.public.icons.favicon;
        let favicon = if favicon.starts_with("https://") {
            favicon.clone()
        } else {
            format!("/{favicon}")
        };
        let locale = &self.public.content.default_locale;
        let slots = [
            ("NAME", escape(&identity.name)),
            ("DESCRIPTION", escape(&identity.description)),
            ("FAVICON", escape(&favicon)),
            ("LOCALE", escape(locale)),
            ("DIRECTION", direction_of(locale).to_owned()),
            ("PREVIEW", self.preview()),
            ("COLOR", background().to_owned()),
            (
                "DATA",
                format!("<script type=\"application/json\" id=\"instance-data\">{data}</script>"),
            ),
        ];
        // In one pass, so that a name with a slot's name in it is left as it is.
        let mut page = String::with_capacity(html.len() + data.len());
        let mut rest = html;
        while let Some((before, after)) = rest.split_once("%INSTANCE_") {
            page.push_str(before);
            let filled = after.split_once('%').and_then(|(name, after)| {
                let (_, value) = slots.iter().find(|(slot, _)| *slot == name)?;
                Some((value, after))
            });
            if let Some((value, after)) = filled {
                page.push_str(value);
                rest = after;
            } else {
                page.push_str("%INSTANCE_");
                rest = after;
            }
        }
        page.push_str(rest);
        Ok(page)
    }

    /// The tags a chat app reads when a link to the instance is pasted.
    fn preview(&self) -> String {
        let identity = &self.public.identity;
        // The app's own address, as a folder, so that a picture's path resolves inside it.
        let mut base = self.public_url.clone();
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        let picture = self.public.icons.social_preview.as_ref();
        let image = picture.and_then(|picture| base.join(picture).ok());
        let card = if image.is_some() {
            "summary_large_image"
        } else {
            "summary"
        };
        let tags = [
            ("property", "og:type", Some("website".to_owned())),
            ("property", "og:site_name", Some(identity.name.clone())),
            ("property", "og:title", Some(identity.name.clone())),
            (
                "property",
                "og:description",
                Some(identity.description.clone()),
            ),
            ("property", "og:url", Some(base.to_string())),
            ("property", "og:image", image.map(String::from)),
            ("name", "twitter:card", Some(card.to_owned())),
        ];
        let written: Vec<String> = tags
            .into_iter()
            .filter_map(|(kind, key, content)| {
                let content = escape(&content?);
                Some(format!("<meta {kind}=\"{key}\" content=\"{content}\" />"))
            })
            .collect();
        written.join("\n    ")
    }

    /// What a phone needs to install the app.
    pub(super) fn manifest(&self) -> Value {
        let PublicConfig {
            identity,
            icons,
            content,
            ..
        } = self.public;
        let icon = |file: &str, purpose: &str| json!({ "src": file, "sizes": "any", "type": kind_of(file), "purpose": purpose });
        json!({
            "name": identity.name,
            "short_name": identity.short_name,
            "description": identity.description,
            "lang": content.default_locale,
            "dir": direction_of(&content.default_locale),
            "start_url": "/",
            "scope": "/",
            "display": "standalone",
            "background_color": background(),
            "theme_color": background(),
            "icons": [icon(&icons.app, "any"), icon(&icons.maskable, "maskable")],
        })
    }

    /// The rules for what the page may load (Content-Security-Policy). Everything comes from the server itself, but
    /// for pictures the instance file has elsewhere, and its voice server.
    pub(super) fn policy(&self, voice: Option<&Url>) -> String {
        let icons = &self.public.icons;
        let mut pictures: Vec<String> = [&icons.favicon, &icons.app, &icons.maskable]
            .into_iter()
            .filter_map(|icon| Url::parse(icon).ok())
            .map(|url| url.origin().ascii_serialization())
            .collect();
        pictures.dedup();
        let pictures: String = pictures.iter().flat_map(|one| [" ", one]).collect();
        let voice = voice.map_or_default(reached_at);
        format!(
            "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; \
             img-src 'self' data: blob:{pictures}; media-src 'self' blob:; worker-src 'self' blob:; \
             connect-src 'self' blob:{voice}; object-src 'none'; base-uri 'none'; form-action 'self'; \
             frame-ancestors 'none'"
        )
    }
}

/// The voice server's address as the browser reaches it: its socket, and the same over HTTP, which it's asked first.
fn reached_at(voice: &Url) -> String {
    let Some(host) = voice.host_str() else {
        return String::new();
    };
    let port = voice
        .port()
        .map_or_else(String::new, |port| format!(":{port}"));
    let (socket, http) = match voice.scheme() {
        "wss" | "https" => ("wss", "https"),
        _ => ("ws", "http"),
    };
    format!(" {socket}://{host}{port} {http}://{host}{port}")
}

/// The media type of a picture, by its name.
pub(super) fn kind_of(file: &str) -> &'static str {
    let end = file.rsplit('.').next().unwrap_or_default();
    match end.to_ascii_lowercase().as_str() {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Has the service worker keep the copy of `url` with this `revision`, so that a phone fetches it again when it changes.
/// Nothing if it doesn't keep one. A file can be listed twice, and a worker whose entries differ doesn't install.
pub(super) fn revise(worker: &str, url: &str, revision: &str) -> Option<String> {
    let entry = format!("{{url:\"{url}\",revision:\"");
    let mut parts = worker.split(&entry);
    let mut revised = parts.next()?.to_owned();
    let mut found = false;
    for part in parts {
        let (_, after) = part.split_once('"')?;
        let _ = write!(revised, "{entry}{revision}\"{after}");
        found = true;
    }
    found.then_some(revised)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::InstanceConfig;

    const INSTANCE: &str = include_str!("../../fixtures/instance/complete.toml");

    fn env(name: &str) -> Option<String> {
        match name {
            crate::config::ENV_DATABASE_URL => Some("postgres://server@localhost/hushfire".into()),
            crate::config::ENV_VALKEY_URL => Some("redis://localhost".into()),
            crate::config::ENV_SMTP_URL => Some("smtp://localhost".into()),
            _ => None,
        }
    }

    #[test]
    fn a_release_becomes_an_instances_app_as_a_build_for_it_would() {
        let config = InstanceConfig::from_toml(INSTANCE, env).unwrap();
        let copy = BTreeMap::new();
        let brand = Brand {
            public: &config.public,
            copy: &copy,
            public_url: &"https://play.example.org/club".parse().unwrap(),
        };
        let page = brand
            .page(include_str!("../../../../apps/web/index.html"))
            .unwrap();
        let (before, after) = page
            .split_once("<script type=\"application/json\"")
            .unwrap();
        let (data, after) = after.split_once("</script>").unwrap();
        let without = format!("{before}{after}");
        assert_eq!(without, include_str!("../../fixtures/webapp/branded.html"));
        let data: Value = serde_json::from_str(data.split_once('>').unwrap().1).unwrap();
        assert_eq!(
            data["instance"],
            serde_json::to_value(&config.public).unwrap()
        );
        let manifest: Value =
            serde_json::from_str(include_str!("../../fixtures/webapp/manifest.json")).unwrap();
        assert_eq!(brand.manifest(), manifest);
    }

    #[test]
    fn nothing_an_instance_is_called_can_get_out_of_its_place() {
        let mut config = InstanceConfig::from_toml(INSTANCE, env).unwrap();
        config.public.identity.name = "</script><b>\"%INSTANCE_DATA%\"".to_owned();
        let copy = BTreeMap::from([("en".to_owned(), "</script>".to_owned())]);
        let brand = Brand {
            public: &config.public,
            copy: &copy,
            public_url: &config.server.public_url,
        };
        let page = brand
            .page("<title>%INSTANCE_NAME%</title>%INSTANCE_DATA%%INSTANCE_NONE%")
            .unwrap();
        assert!(page.starts_with(
            "<title>&#60;/script&#62;&#60;b&#62;&#34;%INSTANCE_DATA%&#34;</title><script"
        ));
        assert_eq!(page.matches("</script>").count(), 1);
        assert!(page.ends_with("%INSTANCE_NONE%"));
    }

    #[test]
    fn languages_go_the_way_theyre_written() {
        for (language, way) in [
            ("en", "ltr"),
            ("pt-BR", "ltr"),
            ("ar", "rtl"),
            ("he-IL", "rtl"),
            ("az-Arab", "rtl"),
            ("ur-Latn", "ltr"),
        ] {
            assert_eq!(direction_of(language), way, "{language}");
        }
    }

    #[test]
    fn a_kept_copy_is_fetched_again_when_it_changes() {
        let worker = "p([{url:\"index.html\",revision:\"old\"},{url:\"a.js\",revision:null}])";
        assert_eq!(
            revise(worker, "index.html", "new").unwrap(),
            "p([{url:\"index.html\",revision:\"new\"},{url:\"a.js\",revision:null}])"
        );
        assert_eq!(revise(worker, "a.js", "new"), None);
        let twice = "p([{url:\"i.svg\",revision:\"1\"},{url:\"i.svg\",revision:\"1\"}])";
        assert_eq!(
            revise(twice, "i.svg", "2").unwrap(),
            twice.replace("\"1\"", "\"2\"")
        );
        assert_eq!(revise(worker, "other", "new"), None);
    }

    #[test]
    fn a_page_reaches_only_its_server_and_what_the_instance_names() {
        let mut config = InstanceConfig::from_toml(INSTANCE, env).unwrap();
        config.public.icons.app = "https://cdn.example.org/icon.png".to_owned();
        let copy = BTreeMap::new();
        let brand = Brand {
            public: &config.public,
            copy: &copy,
            public_url: &config.server.public_url,
        };
        let voice: Url = "wss://voice.example.org:7443/path".parse().unwrap();
        let policy = brand.policy(Some(&voice));
        assert!(policy.contains("img-src 'self' data: blob: https://cdn.example.org;"));
        assert!(policy.contains(
            "connect-src 'self' blob: wss://voice.example.org:7443 https://voice.example.org:7443;"
        ));
        assert!(brand.policy(None).contains("connect-src 'self' blob:;"));
    }
}
