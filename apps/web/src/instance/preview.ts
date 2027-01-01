import type { InstanceConfig } from "./schema";

/** Escapes text for an HTML attribute or text node. */
export function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

/**
 * The tags a chat app such as Discord reads when a link to the instance is pasted, from the
 * instance's branding (ADR 0004): Open Graph, and the card size other apps use. Addresses must be
 * full ones, so the page's address and a picture given as a path need `publicUrl`, the server's
 * `server.public_url`. Without it they're left out, and the link shows the name and description.
 */
export function previewTags(instance: InstanceConfig, publicUrl: string | undefined): string {
  // The app's own address, as a folder, so that a picture's path resolves inside it.
  const base =
    publicUrl === undefined
      ? undefined
      : new URL(publicUrl.endsWith("/") ? publicUrl : `${publicUrl}/`);
  const picture = instance.icons.social_preview;
  const image =
    picture === undefined
      ? undefined
      : picture.startsWith("https://")
        ? picture
        : base && new URL(picture, base).href;
  const tags: [string, string, string | undefined][] = [
    ["property", "og:type", "website"],
    ["property", "og:site_name", instance.identity.name],
    ["property", "og:title", instance.identity.name],
    ["property", "og:description", instance.identity.description],
    ["property", "og:url", base?.href],
    ["property", "og:image", image],
    ["name", "twitter:card", image === undefined ? "summary" : "summary_large_image"],
  ];
  return tags
    .filter((tag): tag is [string, string, string] => tag[2] !== undefined)
    .map(([kind, key, content]) => `<meta ${kind}="${key}" content="${escapeHtml(content)}" />`)
    .join("\n    ");
}
