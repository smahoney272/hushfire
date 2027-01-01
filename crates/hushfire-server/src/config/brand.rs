//! How the instance looks and what it offers: name, icons, links, attribution, theme and games
//! (ADR 0004).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use url::Url;

/// How the instance names itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    /// Full name, shown in titles.
    pub name: String,
    /// Short name, for the installed app's label. At most 12 characters.
    pub short_name: String,
    /// One-line description, for search results, link previews and the installed app.
    pub description: String,
    /// Who runs the instance: a person's name or an organisation's, shown on its Safety settings
    /// page. Some countries' laws require it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator: Option<String>,
}

/// Images that identify the instance. Each is a path served by the web app (such as
/// `instance/favicon.svg`) or an `https` URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icons {
    /// Browser tab icon.
    #[serde(default = "default_favicon")]
    pub favicon: String,
    /// Installed app icon.
    #[serde(default = "default_app_icon")]
    pub app: String,
    /// Installed app icon with a safe zone, for launchers that crop icons to a shape.
    #[serde(default = "default_maskable_icon")]
    pub maskable: String,
    /// The picture a link to the instance shows when it's pasted into a chat app, such as
    /// Discord. A PNG or JPEG about 1200 by 630 pixels. None by default: a link then shows the
    /// name and description alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub social_preview: Option<String>,
}

fn default_favicon() -> String {
    "instance/favicon.svg".to_owned()
}

fn default_app_icon() -> String {
    "instance/app-icon.svg".to_owned()
}

fn default_maskable_icon() -> String {
    "instance/app-icon-maskable.svg".to_owned()
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            favicon: default_favicon(),
            app: default_app_icon(),
            maskable: default_maskable_icon(),
            social_preview: None,
        }
    }
}

/// Links every instance publishes. All are `https` URLs, except that `support` may also be a
/// `mailto:` address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Links {
    /// The source code this instance runs (AGPL section 13). Required.
    pub source_code: Url,
    /// Terms of service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<Url>,
    /// Privacy policy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub privacy: Option<Url>,
    /// Community rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_rules: Option<Url>,
    /// Where to get help: a web page or a `mailto:` address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support: Option<Url>,
}

/// The optional "Powered by Hushfire" attribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attribution {
    /// Whether the attribution is shown.
    pub show: AttributionDisplay,
}

impl Default for Attribution {
    fn default() -> Self {
        Self {
            show: AttributionDisplay::Shown,
        }
    }
}

/// Whether the attribution line is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributionDisplay {
    /// Shown (the default).
    Shown,
    /// Hidden by the operator.
    Hidden,
}

/// The theme a visitor sees before choosing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Whatever the visitor's system prefers (the default).
    #[default]
    System,
    /// The dark theme.
    Night,
    /// The light theme.
    Day,
}

/// A colour token an instance may change (brand book, "Whitelabelling"). Every other token,
/// including the faction colours, is the same on every instance. The web app's
/// `overridableTokens` list must name the same tokens; the shared fixtures check that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeToken {
    /// The accent: links, focus rings and highlights.
    Ember,
    /// Filled accent surfaces, such as primary buttons.
    EmberFill,
    /// Text on filled accent surfaces.
    OnEmber,
    /// Accent marks and icons.
    EmberMark,
    /// The secondary accent.
    Smoke,
}

impl ThemeToken {
    /// Every token an instance may change.
    pub const ALL: [Self; 5] = [
        Self::Ember,
        Self::EmberFill,
        Self::OnEmber,
        Self::EmberMark,
        Self::Smoke,
    ];

    /// The token's name, as written in the file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ember => "ember",
            Self::EmberFill => "ember-fill",
            Self::OnEmber => "on-ember",
            Self::EmberMark => "ember-mark",
            Self::Smoke => "smoke",
        }
    }
}

/// The starting theme and colour overrides for each theme. Tokens left out keep the app's
/// defaults. The web app also checks every override against the contrast rules (ADR 0005).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// The theme a new visitor sees.
    #[serde(default)]
    pub default: ThemeChoice,
    /// Overrides for the night (dark) theme, as `#RGB` or `#RRGGBB` colours.
    #[serde(default)]
    pub night: BTreeMap<ThemeToken, String>,
    /// Overrides for the day (light) theme, as `#RGB` or `#RRGGBB` colours.
    #[serde(default)]
    pub day: BTreeMap<ThemeToken, String>,
}

/// Locale and games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    /// BCP 47 language tag used when a user hasn't chosen one.
    pub default_locale: String,
    /// Game systems players can start on this instance.
    #[serde(default)]
    pub enabled_games: Vec<String>,
    /// The fingerprints of the packs those games are in that don't come with the app, so it can fetch
    /// their words. The server fills it in, and the file can't.
    #[serde(default, skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<String>,
}

impl Default for Content {
    fn default() -> Self {
        Self {
            default_locale: "en".to_owned(),
            enabled_games: Vec::new(),
            packs: Vec::new(),
        }
    }
}
