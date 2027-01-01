/**
 * Puts an instance's branding into the app's page. The server does the same to a release of the app, in
 * `crates/hushfire-server/src/webapp/page.rs`, and a shared fixture keeps the two alike.
 */
import { hearthlight } from "@hushfire/ui/tokens";
import { directionOf } from "../i18n/direction.ts";
import { escapeHtml, previewTags } from "./preview.ts";
import type { InstanceConfig } from "./schema";

/** The colour behind the app while it opens, and round it on a phone. */
const background = hearthlight.night.colors.bg;

/** The page for an instance whose address is `publicUrl`. `data` is what goes in the page for the app to read. */
export function brandPage(
  html: string,
  instance: InstanceConfig,
  publicUrl: string | undefined,
  data = "",
): string {
  const { identity, icons, content } = instance;
  const { favicon } = icons;
  const slots: Record<string, string> = {
    NAME: escapeHtml(identity.name),
    DESCRIPTION: escapeHtml(identity.description),
    FAVICON: escapeHtml(favicon.startsWith("https://") ? favicon : `/${favicon}`),
    LOCALE: escapeHtml(content.default_locale),
    DIRECTION: directionOf(content.default_locale),
    // Link previews in chat apps, which need the instance's own address.
    PREVIEW: previewTags(instance, publicUrl),
    COLOR: background,
    DATA: data,
  };
  return html.replace(/%INSTANCE_([A-Z]+)%/g, (slot, name: string) => slots[name] ?? slot);
}

const kinds: Record<string, string> = {
  svg: "image/svg+xml",
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
  ico: "image/x-icon",
};

/** What a phone needs to install the app. */
export function manifestOf({ identity, icons, content }: InstanceConfig) {
  const icon = (src: string, purpose: "any" | "maskable") => ({
    src,
    sizes: "any",
    type: kinds[/[^.]*$/.exec(src)?.[0].toLowerCase() ?? ""] ?? "application/octet-stream",
    purpose,
  });
  return {
    name: identity.name,
    short_name: identity.short_name,
    description: identity.description,
    lang: content.default_locale,
    dir: directionOf(content.default_locale),
    start_url: "/",
    scope: "/",
    display: "standalone" as const,
    background_color: background,
    theme_color: background,
    icons: [icon(icons.app, "any"), icon(icons.maskable, "maskable")],
  };
}
