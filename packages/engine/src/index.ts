import type { PhoneUse } from "./generated/screen";

export * from "./generated/screen";

/** Everything phones can be used for, in the order it's offered. */
export const PHONE_USES: readonly PhoneUse[] = ["roles", "abilities", "information", "voting"];
