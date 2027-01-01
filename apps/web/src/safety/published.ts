import { instance } from "../instance";
import { optionalLinks } from "../instance/schema";

/** What an operator should tell people. */
export type Told = "operator" | (typeof optionalLinks)[number];

/** What this instance's operator hasn't told people, as the server's `PublicConfig::missing` has it. */
export const missing = (): Told[] => [
  ...(instance.identity.operator ? [] : (["operator"] as const)),
  ...optionalLinks.filter((key) => !instance.links[key]),
];
