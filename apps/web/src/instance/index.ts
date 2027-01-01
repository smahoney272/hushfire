/**
 * The instance this app belongs to: the one it was built for, validated by vite.config.ts, or for a release, the one
 * whose server sent the page.
 */
import type { InstanceConfig } from "./schema";
import { served } from "./served";

declare const __HUSHFIRE_INSTANCE__: InstanceConfig | null;

export { safeLink } from "./served";

/** Its configuration. */
export const instance: InstanceConfig = __HUSHFIRE_INSTANCE__ ?? served().instance;
