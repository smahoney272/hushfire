import { useState } from "react";

/** Stands in for the plugin's module, which only exists in a real build. Nothing to update. */
export const useRegisterSW = () => ({
  needRefresh: useState(false),
  offlineReady: useState(false),
  updateServiceWorker: () => Promise.resolve(),
});
