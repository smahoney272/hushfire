import { Mark, useAnnounce } from "@hushfire/ui";
import { Link, Outlet, useRouter, useRouterState } from "@tanstack/react-router";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { instance } from "../instance";
import { safeLink } from "../instance/served";
import { optionalLinks } from "../instance/schema";
import { NewsLink } from "../news/NewsLink";
import { NewsProvider } from "../news/NewsProvider";
import { isOverlay } from "../room/overlay/parts";
import { Cover, useCover, useStreaming } from "../shared/Cover";
import { SetupNotice } from "../setup/SetupNotice";
import { NoticesToAll } from "./NoticesToAll";
import { UpdateNotice } from "./UpdateNotice";
import "./shell.css";

/** The pages that are private from top to bottom, which nobody should see on a stream. */
const privatePages =
  /^\/(account|console|decision|friends|messages|moderation|news|profile|report|setup|sign-in|team-messages|you)(\/|$)|^\/(spaces|groups)\/[^/]+\/(log|members|messages|reports)(\/|$)/;

/** The page they're on, covered if it's private and other people can see the screen. */
function Page() {
  const { t } = useTranslation();
  const path = useRouterState({ select: ({ location }) => location.pathname });
  const cover = useCover(path);
  if (!privatePages.test(path)) return <Outlet />;
  return (
    <Cover what={t("streaming.what.page")} cover={cover} page>
      <Outlet />
    </Cover>
  );
}

/** Every screen, with the app's frame around it unless it's laid over a stream. */
export function AppShell() {
  const alone = useRouterState({ select: ({ location }) => isOverlay(location.pathname) });
  if (!alone) return <Frame />;
  return (
    <main>
      <Outlet />
    </main>
  );
}

/** The frame around every screen: skip link, header, navigation, main region and footer. */
function Frame() {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const main = useRef<HTMLElement>(null);
  const streaming = useStreaming();
  const router = useRouter();
  const { state: account } = useAccount();
  const team = account.status === "signed-in" ? account.account.team : null;

  // After navigating, move focus to the new page's heading and say where we are.
  useEffect(
    () =>
      router.subscribe("onRendered", (event) => {
        if (!event.fromLocation || event.fromLocation.pathname === event.toLocation.pathname) {
          return;
        }
        const heading = main.current?.querySelector("h1");
        if (heading) {
          heading.setAttribute("tabindex", "-1");
          heading.focus();
          announce(heading.textContent);
        }
      }),
    [router, announce],
  );

  const links = optionalLinks.filter((key) => instance.links[key]);

  return (
    <NewsProvider>
      <div className="shell">
        <a className="shell__skip" href="#main">
          {t("app.skipToMain")}
        </a>
        <header className="shell__header">
          <Link to="/" className="shell__brand" aria-label={t("app.home")}>
            <Mark size={32} />
            <span className="shell__brand-name">{instance.identity.name}</span>
          </Link>
          <nav aria-label={t("nav.label")}>
            <ul className="shell__nav">
              <li>
                <Link to="/" activeOptions={{ exact: true }}>
                  {t("nav.home")}
                </Link>
              </li>
              <li>
                <Link to="/in-person">{t("nav.inPerson")}</Link>
              </li>
              {instance.rooms.online === "off" ? null : (
                <li>
                  <Link to="/online">{t("nav.online")}</Link>
                </li>
              )}
              {instance.rooms.online === "public" ? (
                <li>
                  <Link to="/games">{t("directory.title")}</Link>
                </li>
              ) : null}
              <NewsLink />
              {account.status === "signed-in" ? (
                <li>
                  <Link to="/spaces">{t("nav.spaces")}</Link>
                </li>
              ) : null}
              <li>
                <Link to="/table/sample">{t("nav.sampleTable")}</Link>
              </li>
              <li>
                <Link to="/settings">{t("nav.settings")}</Link>
              </li>
              {team === "moderator" || team === "operator" ? (
                <li>
                  <Link to="/moderation">{t("nav.moderation")}</Link>
                </li>
              ) : null}
              {team === "operator" ? (
                <li>
                  <Link to="/console">{t("nav.console")}</Link>
                </li>
              ) : null}
              {team === "auditor" ? (
                <li>
                  <Link to="/console/log">{t("console.log.title")}</Link>
                </li>
              ) : null}
              {account.status === "off" ? null : account.status === "signed-in" ? (
                <li>
                  <Link to="/account">
                    {account.account.unseen > 0
                      ? t("nav.accountNews", { count: account.account.unseen })
                      : t("nav.account")}
                  </Link>
                </li>
              ) : (
                <li>
                  <Link to="/sign-in">{t("nav.signIn")}</Link>
                </li>
              )}
            </ul>
          </nav>
        </header>
        {streaming ? (
          <p className="shell__covered hf-small">
            {t("streaming.on")} <Link to="/settings">{t("streaming.change")}</Link>
          </p>
        ) : null}
        <UpdateNotice />
        <SetupNotice />
        <NoticesToAll />
        <main id="main" ref={main} tabIndex={-1} className="shell__main">
          <Page />
        </main>
        <footer className="shell__footer" aria-label={t("footer.label")}>
          <ul className="shell__footer-links">
            <li>
              <a href={safeLink(instance.links.source_code)}>{t("footer.source")}</a>
            </li>
            <li>
              <Link to="/report">{t("footer.report")}</Link>
            </li>
            <li>
              <Link to="/safety">{t("footer.safety")}</Link>
            </li>
            {links.map((key) => (
              <li key={key}>
                <a href={safeLink(instance.links[key])}>{t(`footer.${key}`)}</a>
              </li>
            ))}
          </ul>
          {instance.attribution.show === "shown" ? (
            <p className="shell__powered hf-small">
              <Mark size={16} />
              {t("footer.poweredBy")}
            </p>
          ) : null}
        </footer>
      </div>
    </NewsProvider>
  );
}
