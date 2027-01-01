/**
 * The player's display settings (ADR 0005): theme, motion and font. Each follows the system
 * setting until the player overrides it, and is kept on this device only.
 */
import type { ThemeId } from "@hushfire/ui/tokens";

/** Follow the system, or a fixed choice. */
export type ThemePreference = "system" | ThemeId;
/** Full, Calm (short crossfades) or Off (instant), or follow the system. */
export type MotionPreference = "system" | "full" | "calm" | "off";
/** High contrast, or not, or follow the system. */
export type ContrastPreference = "system" | "normal" | "high";
/** The space between letters, words and lines. */
export type SpacingPreference = "normal" | "wide";
/** The display face, or the readable UI face everywhere. */
export type FontPreference = "brand" | "readable";

/** How much of the story a screen reader reads out: every line, or not the game's own bookkeeping. */
export type StoryTelling = "all" | "brief";

/**
 * What a screen reader reads out in a vote: the key moments, those and a running count, or every ballot
 * too.
 */
export type VoteTelling = "key" | "count" | "every";

/**
 * When a screen reader reads out the time left: never, a warning at a minute and at ten seconds, or more
 * often.
 */
export type TimeTelling = "never" | "warnings" | "often";

/** How a device warns that time is running out, besides on the screen. */
export type TimeWarning = "both" | "sound" | "buzz" | "off";

/** What the game is waiting for, on a phone: by itself until it's answered, or above the table. */
export type AskShown = "alone" | "table";

/** Something this phone does at a real table, or doesn't. */
export type OnOff = "on" | "off";

/** All display settings. */
export interface Settings {
  theme: ThemePreference;
  contrast: ContrastPreference;
  motion: MotionPreference;
  font: FontPreference;
  spacing: SpacingPreference;
  story: StoryTelling;
  votes: VoteTelling;
  time: TimeTelling;
  /** How it warns that time is running out in an online game. */
  warns: TimeWarning;
  asks: AskShown;
  /** Whether a phone at a real table goes dark for the night, whatever its theme. */
  dim: OnOff;
  /** Whether it buzzes when the night moves on. */
  buzz: OnOff;
  /** Whether other people can see this screen, so what's private is covered until it's asked for. */
  streaming: OnOff;
}

/** The choices for each setting, in the order they are offered. */
export const choices = {
  theme: ["system", "night", "day"],
  contrast: ["system", "normal", "high"],
  motion: ["system", "full", "calm", "off"],
  font: ["brand", "readable"],
  spacing: ["normal", "wide"],
  story: ["all", "brief"],
  votes: ["key", "count", "every"],
  time: ["warnings", "often", "never"],
  warns: ["both", "sound", "buzz", "off"],
  asks: ["alone", "table"],
  dim: ["on", "off"],
  buzz: ["on", "off"],
  streaming: ["off", "on"],
} as const satisfies { [K in keyof Settings]: readonly Settings[K][] };

/** Everything as designed, following the device where it can. An instance chooses its own theme to start on. */
export const designed: Settings = {
  theme: "system",
  contrast: "system",
  motion: "system",
  font: "brand",
  spacing: "normal",
  story: "all",
  votes: "count",
  time: "warnings",
  warns: "both",
  asks: "alone",
  dim: "on",
  buzz: "on",
  streaming: "off",
};

const storageKey = "hushfire.settings.v1";

/** Reads saved settings, falling back to the defaults for anything missing or unknown. */
export function loadSettings(defaults: Settings, storage: Storage = localStorage): Settings {
  let saved: Partial<Record<keyof Settings, unknown>> = {};
  try {
    saved = JSON.parse(storage.getItem(storageKey) ?? "{}") as typeof saved;
  } catch {
    // A corrupt entry falls back to the defaults.
  }
  const pick = <K extends keyof Settings>(key: K): Settings[K] =>
    (choices[key] as readonly unknown[]).includes(saved[key])
      ? (saved[key] as Settings[K])
      : defaults[key];
  return {
    theme: pick("theme"),
    contrast: pick("contrast"),
    motion: pick("motion"),
    font: pick("font"),
    spacing: pick("spacing"),
    story: pick("story"),
    votes: pick("votes"),
    time: pick("time"),
    warns: pick("warns"),
    asks: pick("asks"),
    dim: pick("dim"),
    buzz: pick("buzz"),
    streaming: pick("streaming"),
  };
}

/** Saves settings on this device. */
export function saveSettings(settings: Settings, storage: Storage = localStorage): void {
  storage.setItem(storageKey, JSON.stringify(settings));
}

/** What the system asks for, read from media queries. */
export interface SystemPreferences {
  dark: boolean;
  reducedMotion: boolean;
  moreContrast: boolean;
}

/** Reads the system preferences. */
export function systemPreferences(): SystemPreferences {
  return {
    dark: window.matchMedia("(prefers-color-scheme: dark)").matches,
    reducedMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    moreContrast: window.matchMedia("(prefers-contrast: more)").matches,
  };
}

/** What the page looks like, with the system's choices filled in. */
export interface Resolved {
  theme: ThemeId;
  contrast: "normal" | "high";
  motion: "full" | "calm" | "off";
  font: FontPreference;
  spacing: SpacingPreference;
}

/**
 * Resolves settings against the system. With no system preference the room is Night, the
 * brand default; reduced motion means Calm, which keeps short crossfades.
 */
export function resolveSettings(settings: Settings, system: SystemPreferences): Resolved {
  return {
    theme: settings.theme === "system" ? (system.dark ? "night" : "day") : settings.theme,
    contrast:
      settings.contrast === "system"
        ? system.moreContrast
          ? "high"
          : "normal"
        : settings.contrast,
    motion:
      settings.motion === "system" ? (system.reducedMotion ? "calm" : "full") : settings.motion,
    font: settings.font,
    spacing: settings.spacing,
  };
}

/** Puts the resolved settings on the root element, where the CSS reads them. */
export function applyResolved(resolved: Resolved, root: HTMLElement = document.documentElement) {
  root.dataset.theme = resolved.theme;
  root.dataset.motion = resolved.motion;
  root.dataset.font = resolved.font;
  root.dataset.contrast = resolved.contrast;
  root.dataset.spacing = resolved.spacing;
}
