import { AnnouncerProvider } from "@hushfire/ui";
import { RouterProvider, type RouterHistory } from "@tanstack/react-router";
import { useMemo } from "react";
import { I18nextProvider } from "react-i18next";
import { AccountProvider } from "./account/AccountProvider";
import { copy, createI18n } from "./i18n";
import { instance } from "./instance";
import { createAppRouter } from "./router";
import { designed } from "./settings/settings";
import { SettingsProvider } from "./settings/SettingsProvider";

const defaults = { ...designed, theme: instance.theme.default };

/** The whole app: translation, settings, the announcer, the signed-in account and the router. */
export function App({ history }: { history?: RouterHistory }) {
  const i18n = useMemo(
    () => createI18n(instance.identity.name, instance.content.default_locale, copy),
    [],
  );
  const router = useMemo(() => createAppRouter(history), [history]);
  return (
    <I18nextProvider i18n={i18n}>
      <SettingsProvider defaults={defaults}>
        <AnnouncerProvider>
          <AccountProvider>
            <RouterProvider router={router} />
          </AccountProvider>
        </AnnouncerProvider>
      </SettingsProvider>
    </I18nextProvider>
  );
}
