/** Builds the page's theme from Hearthlight and the instance's overrides. */
import { highContrast } from "@hushfire/ui/contrast";
import {
  applyOverrides,
  hearthlight,
  themeCss,
  themeIds,
  type Theme,
  type ThemeId,
} from "@hushfire/ui/tokens";
import type { InstanceConfig } from "./schema";

/** The instance's two themes. */
export function instanceThemes(config: InstanceConfig): Record<ThemeId, Theme> {
  return Object.fromEntries(
    themeIds.map((id) => [id, applyOverrides(hearthlight[id], config.theme[id])]),
  ) as Record<ThemeId, Theme>;
}

/** Writes the theme's custom properties into a style element in the head. */
export function installTheme(config: InstanceConfig, doc: Document = document): void {
  const id = "hf-theme";
  const style = doc.getElementById(id) ?? doc.head.appendChild(doc.createElement("style"));
  style.id = id;
  const themes = instanceThemes(config);
  style.textContent = themeCss(themes, {
    night: highContrast(themes.night),
    day: highContrast(themes.day),
  });
}
