import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { Streaming } from "../shared/Cover";
import {
  applyResolved,
  loadSettings,
  resolveSettings,
  saveSettings,
  systemPreferences,
  type Resolved,
  type Settings,
  type AskShown,
  type StoryTelling,
  type TimeTelling,
  type TimeWarning,
  type VoteTelling,
} from "./settings";

interface SettingsContextValue {
  settings: Settings;
  resolved: Resolved;
  update: (change: Partial<Settings>) => void;
  /** Makes the page dark for now, or lets it go back to its theme. */
  darken: (dark: boolean) => void;
}

const SettingsContext = createContext<SettingsContextValue | null>(null);

/** Holds the display settings, keeps them saved, and applies them to the page. */
export function SettingsProvider({
  defaults,
  children,
}: {
  defaults: Settings;
  children: ReactNode;
}) {
  const [settings, setSettings] = useState(() => loadSettings(defaults));
  const [system, setSystem] = useState(systemPreferences);
  const [dark, darken] = useState(false);

  useEffect(() => {
    const queries = [
      window.matchMedia("(prefers-color-scheme: dark)"),
      window.matchMedia("(prefers-reduced-motion: reduce)"),
      window.matchMedia("(prefers-contrast: more)"),
    ];
    const onChange = () => setSystem(systemPreferences());
    for (const q of queries) q.addEventListener("change", onChange);
    return () => {
      for (const q of queries) q.removeEventListener("change", onChange);
    };
  }, []);

  const resolved = useMemo(() => {
    const chosen = resolveSettings(settings, system);
    return dark ? { ...chosen, theme: "night" as const } : chosen;
  }, [settings, system, dark]);
  useEffect(() => applyResolved(resolved), [resolved]);

  const value = useMemo<SettingsContextValue>(
    () => ({
      settings,
      resolved,
      darken,
      update: (change) =>
        setSettings((prev) => {
          const next = { ...prev, ...change };
          saveSettings(next);
          return next;
        }),
    }),
    [settings, resolved],
  );
  return (
    <SettingsContext.Provider value={value}>
      <Streaming.Provider value={settings.streaming === "on"}>{children}</Streaming.Provider>
    </SettingsContext.Provider>
  );
}

/** What a screen reader reads out in votes. The usual amount where nothing holds the settings. */
export const useVoteTelling = (): VoteTelling =>
  useContext(SettingsContext)?.settings.votes ?? "count";

/** How much of the story a screen reader reads out. All of it where nothing holds the settings. */
export const useStoryTelling = (): StoryTelling =>
  useContext(SettingsContext)?.settings.story ?? "all";

/** When a screen reader reads out the time left. The usual warnings where nothing holds the settings. */
export const useTimeTelling = (): TimeTelling =>
  useContext(SettingsContext)?.settings.time ?? "warnings";

/** How this device warns that time is running out. It doesn't where nothing holds the settings. */
export const useTimeWarning = (): TimeWarning =>
  useContext(SettingsContext)?.settings.warns ?? "off";

/** How a phone shows what the game is waiting for. By itself where nothing holds the settings. */
export const useAskShown = (): AskShown => useContext(SettingsContext)?.settings.asks ?? "alone";

/** How much moves on this screen. Nothing where nothing holds the settings. */
export const useMotionLevel = (): Resolved["motion"] =>
  useContext(SettingsContext)?.resolved.motion ?? "off";

const nothing = () => {};

/** What this phone does through the night at a real table. Nothing where nothing holds the settings. */
export function useNightSettings() {
  const held = useContext(SettingsContext);
  return {
    dim: held?.settings.dim === "on",
    buzz: held?.settings.buzz === "on",
    darken: held?.darken ?? nothing,
  };
}

/** The display settings and a way to change them. */
export function useSettings(): SettingsContextValue {
  const value = useContext(SettingsContext);
  if (!value) throw new Error("useSettings needs a SettingsProvider");
  return value;
}
