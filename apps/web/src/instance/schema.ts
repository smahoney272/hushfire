/**
 * Instance configuration (ADR 0004): everything that identifies an instance to its players.
 *
 * The instance has one TOML file, read by both the server and this app. Its public part is
 * defined by `PublicConfig` in `crates/hushfire-server/src/config/mod.rs`, which is also what the
 * server sends at `GET /api/instance`. This module mirrors that definition field for field, and
 * its tests check it against the shared fixtures in `crates/hushfire-server/fixtures/instance`,
 * so the two can't drift. (These types become generated ones with the screen format, build
 * item 12.)
 *
 * The app reads the file at build time, so the offline PWA carries the brand of the instance it
 * came from. It also checks theme overrides against the contrast rules, and rejects a theme that
 * fails them with a passing shade suggested.
 */
import { checkContrast } from "@hushfire/ui/contrast";
import {
  applyOverrides,
  hearthlight,
  overridableTokens,
  themeIds,
  type ThemeId,
  type ThemeOverrides,
} from "@hushfire/ui/tokens";
import { parse as parseToml } from "smol-toml";
import type { Audience } from "../room/generated/protocol";

/** The configuration format version this build reads. */
export const CURRENT_VERSION = 1;

/** The theme a new visitor sees: one of the two, or whatever their system prefers. */
export type DefaultTheme = ThemeId | "system";

/** Who can play online: nobody, or anyone sent a room's link. */
export type OnlineRooms = "off" | "invite_only" | "public";

/** The youngest anyone can be to play on an instance. Never below 13. */
export type MinimumAge = 13 | 16 | 18;

const minimumAges: readonly unknown[] = [13, 16, 18];
const audiences: readonly Audience[] = ["mixed", "adults-only", "teens-only"];
/** What each safety preset sets of what the app is told. The server has the rest. */
const flagship = { id: "flagship", minimumAge: 13, audiences: ["mixed", "adults-only"] };
const safetyPresets = [
  flagship,
  { id: "adults-only", minimumAge: 18, audiences: ["adults-only"] },
  { id: "strict-for-minors", minimumAge: 13, audiences: ["mixed", "adults-only"] },
];

/** The public instance configuration, as the server serves it. */
export interface InstanceConfig {
  identity: {
    name: string;
    /** At most 12 characters. */
    short_name: string;
    description: string;
    /** Who runs the instance, for its Safety settings page. */
    operator?: string;
  };
  /** Paths served by the app, or https URLs. */
  icons: {
    favicon: string;
    app: string;
    maskable: string;
    /** The picture a pasted link shows in chat apps. None by default. */
    social_preview?: string;
  };
  links: {
    /** The source the instance runs (AGPL section 13). Required. */
    source_code: string;
    terms?: string;
    privacy?: string;
    community_rules?: string;
    /** An https page or a mailto: address. */
    support?: string;
  };
  attribution: {
    show: "shown" | "hidden";
  };
  theme: {
    default: DefaultTheme;
  } & Record<ThemeId, ThemeOverrides>;
  content: {
    default_locale: string;
    enabled_games: string[];
    /** The packs of those games that don't come with the app, by fingerprint. Only a server says. */
    packs?: string[];
  };
  rooms: {
    /** Who can play online. */
    online: OnlineRooms;
    /** A room is deleted this many days after it was last used. */
    keep_days: number;
    /** What people write is deleted after this many days, or sooner if a space says so. */
    keep_chat_days: number;
    /** How a game went is kept this many days, if anyone under 18 could be in it. */
    keep_minors_games_days: number;
    /** Who a new room is for, unless whoever opens it chooses another. */
    audience: Audience;
    /** Whether anyone can read which games are listed, without an account. */
    feed: boolean;
  };
  /** Who may play, by age. */
  safety: {
    minimum_age: MinimumAge;
    /** Who rooms can be for. */
    audiences: Audience[];
    /** Whether adults can put a photo of their own on their profile. */
    photos: boolean;
  };
  /** Accounts and how people sign in (ADR 0026). No methods means no accounts. */
  accounts: {
    methods: SignInMethod[];
  };
}

/** A way to sign in, each turned on by the operator. */
export type SignInMethod = "email" | "passkey" | "discord";

const signInMethods: readonly SignInMethod[] = ["email", "passkey", "discord"];

/** The optional links, in the order the footer shows them. */
export const optionalLinks = ["terms", "privacy", "community_rules", "support"] as const;

/**
 * The outcome of reading a config: the config and the Fluent file with the instance's own words in
 * each language, or every problem found.
 */
export type ParseResult =
  | { ok: true; config: InstanceConfig; copy: Record<string, string> }
  | { ok: false; errors: string[] };

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => typeof v === "object" && v !== null && !Array.isArray(v);

const DEFAULT_ICONS: Required<Omit<InstanceConfig["icons"], "social_preview">> = {
  favicon: "instance/favicon.svg",
  app: "instance/app-icon.svg",
  maskable: "instance/app-icon-maskable.svg",
};

/**
 * Sections of the file this app reads. `instance`, `server`, `database` and `mail` stay on the
 * server.
 */
const sections = [
  "identity",
  "icons",
  "links",
  "attribution",
  "theme",
  "content",
  "rooms",
  "safety",
  "accounts",
  "copy",
] as const;
const serverOnly = [
  "version",
  "instance",
  "server",
  "database",
  "mail",
  "discord",
  "voice",
  "nodes",
  "names",
  "limits",
  "packs",
  "updates",
  "chat",
];

const isHttps = (v: string) => {
  if (!v.startsWith("https://")) return false;
  try {
    return new URL(v).host !== "";
  } catch {
    return false;
  }
};
const isHexColour = (v: string) => /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(v);
const isAsset = (v: string) =>
  isHttps(v) ||
  (v.length > 0 &&
    v.length <= 256 &&
    /^[A-Za-z0-9._/-]+$/.test(v) &&
    v.split("/").every((s) => s !== "" && s !== "." && s !== ".."));
const isLanguageTag = (v: string) => /^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$/.test(v);
const isFluentFile = (v: unknown): v is string =>
  typeof v === "string" && /^[A-Za-z0-9_-][A-Za-z0-9._-]*\.ftl$/.test(v);
const isGameId = (v: string) => /^[a-z][a-z0-9-]{0,63}$/.test(v);

/** Reads the instance file's TOML text. */
export function parseInstanceToml(text: string): ParseResult {
  let raw: unknown;
  try {
    raw = parseToml(text);
  } catch (error) {
    return { ok: false, errors: [`not valid TOML: ${(error as Error).message}`] };
  }
  return parseInstanceConfig(raw);
}

/**
 * Validates a parsed instance file, collecting every error rather than the first. Only the
 * public sections are read, so nothing from the others, such as `[database]` or `[names]`, can reach
 * the bundle.
 */
export function parseInstanceConfig(raw: unknown): ParseResult {
  if (!isObj(raw)) return { ok: false, errors: ["config must be a table of sections"] };
  if (raw.version !== CURRENT_VERSION) {
    return {
      ok: false,
      errors: [`version ${String(raw.version)} is not supported; this build reads version 1`],
    };
  }

  const errors: string[] = [];
  const unknownKeys = (obj: Obj, allowed: readonly string[], path: string) => {
    for (const key of Object.keys(obj)) {
      if (!allowed.includes(key)) errors.push(`${path}${key} is not a known field`);
    }
  };
  unknownKeys(raw, [...sections, ...serverOnly], "");

  const section = (key: string, required: boolean): Obj => {
    const v = raw[key];
    if (v === undefined && !required) return {};
    if (!isObj(v)) {
      errors.push(`[${key}] must be a section`);
      return {};
    }
    return v;
  };
  const str = (obj: Obj, key: string, path: string, fallback?: string): string => {
    const v = obj[key];
    if (v === undefined && fallback !== undefined) return fallback;
    if (typeof v !== "string" || v.trim() === "") {
      errors.push(`${path}.${key} must be a non-empty string`);
      return "";
    }
    return v;
  };

  // [identity]
  const identity = section("identity", true);
  unknownKeys(identity, ["name", "short_name", "description", "operator"], "identity.");
  const name = str(identity, "name", "identity");
  const shortName = str(identity, "short_name", "identity");
  const description = str(identity, "description", "identity");
  const operator =
    identity.operator === undefined ? undefined : str(identity, "operator", "identity");
  // Counted in code points, as the server counts.
  if (Array.from(shortName).length > 12) {
    errors.push("identity.short_name must be 12 characters or fewer, to fit under an app icon");
  }

  // [icons]
  const icons = section("icons", false);
  unknownKeys(icons, [...Object.keys(DEFAULT_ICONS), "social_preview"], "icons.");
  const icon = (key: keyof typeof DEFAULT_ICONS) => {
    const value = str(icons, key, "icons", DEFAULT_ICONS[key]);
    if (value && !isAsset(value)) {
      errors.push(
        `icons.${key} must be a path served by the app, such as instance/icon.svg, or an https URL`,
      );
    }
    return value;
  };
  const configIcons: InstanceConfig["icons"] = {
    favicon: icon("favicon"),
    app: icon("app"),
    maskable: icon("maskable"),
  };
  if (icons.social_preview !== undefined) {
    const preview = str(icons, "social_preview", "icons");
    if (preview && !isAsset(preview)) {
      errors.push(
        "icons.social_preview must be a path served by the app, such as instance/preview.png, or an https URL",
      );
    }
    configIcons.social_preview = preview;
  }

  // [links]
  const links = section("links", true);
  unknownKeys(links, ["source_code", ...optionalLinks], "links.");
  const sourceCode = str(links, "source_code", "links");
  if (sourceCode && !isHttps(sourceCode)) errors.push("links.source_code must be an https URL");
  const configLinks: InstanceConfig["links"] = { source_code: sourceCode };
  for (const key of optionalLinks) {
    if (links[key] === undefined) continue;
    const value = str(links, key, "links");
    const mailto = key === "support" && /^mailto:.+/.test(value);
    if (value && !isHttps(value) && !mailto) {
      errors.push(
        key === "support"
          ? "links.support must be an https URL or a mailto: address"
          : `links.${key} must be an https URL`,
      );
    }
    configLinks[key] = value;
  }

  // [attribution]
  const attribution = section("attribution", false);
  unknownKeys(attribution, ["show"], "attribution.");
  const show = attribution.show ?? "shown";
  if (show !== "shown" && show !== "hidden") {
    errors.push('attribution.show must be "shown" or "hidden"');
  }

  // [theme]
  const theme = section("theme", false);
  unknownKeys(theme, ["default", ...themeIds], "theme.");
  const defaultTheme = theme.default ?? "system";
  if (!(defaultTheme === "system" || themeIds.includes(defaultTheme as ThemeId))) {
    errors.push(`theme.default must be one of system, ${themeIds.join(", ")}`);
  }
  const overrides = {} as Record<ThemeId, ThemeOverrides>;
  for (const id of themeIds) {
    const values = theme[id] ?? {};
    const themeOverrides: ThemeOverrides = {};
    overrides[id] = themeOverrides;
    if (!isObj(values)) {
      errors.push(`[theme.${id}] must be a section`);
      continue;
    }
    for (const [token, value] of Object.entries(values)) {
      if (!overridableTokens.includes(token as never)) {
        errors.push(
          `theme.${id}.${token} can't be changed; instances may set ${overridableTokens.join(", ")}`,
        );
      } else if (typeof value !== "string" || !isHexColour(value)) {
        errors.push(`theme.${id}.${token} must be a #RGB or #RRGGBB colour`);
      } else {
        themeOverrides[token as (typeof overridableTokens)[number]] = value;
      }
    }
    const colors = applyOverrides(hearthlight[id], themeOverrides).colors;
    for (const v of checkContrast(colors)) {
      errors.push(
        `theme.${id}: ${v.fg} on ${v.bg} is ${v.ratio.toFixed(2)}:1, needs ${v.min}:1 for ${v.why}; try ${v.suggestion}`,
      );
    }
  }

  // [content]
  const content = section("content", false);
  unknownKeys(content, ["default_locale", "enabled_games"], "content.");
  const defaultLocale = str(content, "default_locale", "content", "en");
  if (defaultLocale && !isLanguageTag(defaultLocale)) {
    errors.push("content.default_locale must be a language tag such as en or pt-BR");
  }
  const games = content.enabled_games ?? [];
  const enabledGames: string[] = [];
  if (!Array.isArray(games)) errors.push("content.enabled_games must be a list");
  else {
    for (const game of games) {
      if (typeof game === "string" && isGameId(game)) enabledGames.push(game);
      else errors.push("content.enabled_games: game ids use lowercase letters, digits and hyphens");
    }
  }

  // [rooms]
  const rooms = section("rooms", false);
  unknownKeys(
    rooms,
    ["online", "keep_days", "keep_chat_days", "keep_minors_games_days", "audience", "feed"],
    "rooms.",
  );
  const online = rooms.online ?? "off";
  if (online !== "off" && online !== "invite_only" && online !== "public") {
    errors.push('rooms.online must be "off", "invite_only" or "public"');
  }
  const daysOf = (key: string, usual: number): number => {
    const days = rooms[key] ?? usual;
    if (typeof days === "number" && Number.isInteger(days) && days >= 1 && days <= 365) return days;
    errors.push(`rooms.${key} must be a whole number from 1 to 365`);
    return usual;
  };
  const keepDays = daysOf("keep_days", 30);
  const keepChatDays = daysOf("keep_chat_days", 30);
  const keepMinorsGamesDays = daysOf("keep_minors_games_days", 90);
  const roomAudience = rooms.audience ?? "mixed";
  if (!audiences.includes(roomAudience as Audience)) {
    errors.push(`rooms.audience must be one of ${audiences.join(", ")}`);
  }
  const feed = rooms.feed ?? false;
  if (typeof feed !== "boolean") {
    errors.push("rooms.feed must be true or false");
  } else if (feed && online !== "public") {
    errors.push('rooms.feed needs rooms.online to be "public"');
  }

  // [safety]
  const safety = section("safety", false);
  unknownKeys(safety, ["preset", "minimum_age", "audiences"], "safety.");
  const preset = safetyPresets.find((p) => p.id === (safety.preset ?? "flagship"));
  if (!preset) {
    errors.push(`safety.preset must be one of ${safetyPresets.map((p) => p.id).join(", ")}`);
  }
  const { minimumAge: usualAge, audiences: usualAudiences } = preset ?? flagship;
  const minimumAge = safety.minimum_age ?? usualAge;
  if (!minimumAges.includes(minimumAge)) {
    errors.push("safety.minimum_age must be 13, 16 or 18. Nobody under 13 can play");
  }
  const offered = safety.audiences ?? usualAudiences;
  const offeredAudiences: Audience[] = [];
  if (!Array.isArray(offered)) errors.push("safety.audiences must be a list");
  else {
    for (const audience of offered) {
      if (!audiences.includes(audience as Audience)) {
        errors.push(`safety.audiences: each must be one of ${audiences.join(", ")}`);
      } else if (offeredAudiences.includes(audience as Audience)) {
        errors.push("safety.audiences lists an audience twice");
      } else offeredAudiences.push(audience as Audience);
    }
    if (offered.length === 0) errors.push("safety.audiences must offer at least one audience");
    if (offeredAudiences.includes("teens-only")) {
      errors.push(
        "safety.audiences can't have teens-only, which an operator turns on in the app after the safeguarding checklist",
      );
    }
    if (minimumAge === 18 && offeredAudiences.includes("mixed")) {
      errors.push(
        "safety.audiences: mixed rooms are for under-18s too, which minimum_age 18 doesn't allow",
      );
    }
    if (!offeredAudiences.includes(roomAudience as Audience)) {
      errors.push("rooms.audience must be one of the audiences in safety.audiences");
    }
  }

  // [accounts]
  const accounts = section("accounts", false);
  unknownKeys(accounts, ["methods"], "accounts.");
  const methods = accounts.methods ?? [];
  const signIn: SignInMethod[] = [];
  if (!Array.isArray(methods)) errors.push("accounts.methods must be a list");
  else {
    for (const method of methods) {
      if (!signInMethods.includes(method as SignInMethod)) {
        errors.push(`accounts.methods: each must be one of ${signInMethods.join(", ")}`);
      } else if (signIn.includes(method as SignInMethod)) {
        errors.push("accounts.methods lists a method twice");
      } else signIn.push(method as SignInMethod);
    }
  }

  // [copy]
  const copy: Record<string, string> = {};
  for (const [language, file] of Object.entries(section("copy", false))) {
    if (!isLanguageTag(language)) {
      errors.push(`copy.${language} isn't a language tag such as en or pt-BR`);
    } else if (!isFluentFile(file)) {
      errors.push(
        `copy.${language} must be the name of a .ftl file beside this one, such as copy.en.ftl`,
      );
    } else copy[language] = file;
  }

  if (errors.length > 0) return { ok: false, errors };
  return {
    ok: true,
    copy,
    config: {
      identity: {
        name,
        short_name: shortName,
        description,
        ...(operator === undefined ? {} : { operator }),
      },
      icons: configIcons,
      links: configLinks,
      attribution: { show: show as "shown" | "hidden" },
      theme: { default: defaultTheme as DefaultTheme, ...overrides },
      content: { default_locale: defaultLocale, enabled_games: enabledGames },
      rooms: {
        online: online as OnlineRooms,
        keep_days: keepDays,
        keep_chat_days: keepChatDays,
        keep_minors_games_days: keepMinorsGamesDays,
        audience: roomAudience as Audience,
        feed: feed as boolean,
      },
      safety: { minimum_age: minimumAge as MinimumAge, audiences: offeredAudiences, photos: true },
      accounts: { methods: signIn },
    },
  };
}
