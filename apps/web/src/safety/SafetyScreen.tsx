import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { safeLink } from "../instance/served";
import { optionalLinks } from "../instance/schema";
import { countriesIn } from "../shared/countries";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchSafety } from "./api";
import type { SafetyPage } from "./generated/protocol";
import { missing } from "./published";
import { meaning, settingNames, type SettingName } from "./words";
import "./safety.css";

/** The page every instance publishes: its safety settings, and where they aren't the defaults. */
export function SafetyScreen() {
  const { t } = useTranslation();
  usePageTitle(t("safety.title"));
  const [page, setPage] = useState<SafetyPage | "loading" | "failed">("loading");
  const load = useCallback(async () => setPage((await fetchSafety()) ?? "failed"), []);
  useEffect(() => {
    let live = true;
    void fetchSafety().then((answer) => {
      if (live) setPage(answer ?? "failed");
    });
    return () => {
      live = false;
    };
  }, []);

  return (
    <div className="safety">
      <h1 className="hf-title">{t("safety.title")}</h1>
      <p>{t("safety.lead", { name: instance.identity.name })}</p>
      {instance.rooms.online === "off" ? <p>{t("safety.offline")}</p> : null}
      {page === "loading" ? <p role="status">{t("safety.loading")}</p> : null}
      {page === "failed" ? (
        <div className="safety__part">
          <p role="alert">{t("safety.problem")}</p>
          <div>
            <Button
              onClick={() => {
                setPage("loading");
                void load();
              }}
            >
              {t("safety.retry")}
            </Button>
          </div>
        </div>
      ) : null}
      {typeof page === "object" ? <Departures page={page} /> : null}
      <section className="safety__part">
        <h2 className="hf-heading">{t("safety.fixed.title")}</h2>
        <ul className="safety__fixed">
          <li>{t("safety.fixed.age")}</li>
          <li>{t("safety.fixed.blocks")}</li>
        </ul>
        <div>
          <p>{t("safety.fixed.source")}</p>
          <a href={safeLink(instance.links.source_code)}>{t("safety.fixed.sourceLink")}</a>
        </div>
      </section>
      {typeof page === "object" ? (
        <>
          <section className="safety__part">
            <h2 className="hf-heading">{t("safety.now.title")}</h2>
            <Rules page={page} names={settingNames} />
          </section>
          <Countries page={page} />
          <Safeguarding page={page} />
        </>
      ) : null}
      <Operator />
    </div>
  );
}

/** Where the instance isn't as recommended. */
function Departures({ page }: { page: SafetyPage }) {
  const { t, i18n } = useTranslation();
  return (
    <section className="safety__part">
      <h2 className="hf-heading">{t("safety.differs.title")}</h2>
      <p>{t("safety.differs.lead")}</p>
      {page.departures.length === 0 ? <p>{t("safety.differs.none")}</p> : null}
      <ul className="safety__departures">
        {page.departures.map(({ setting, direction }) => (
          <li key={setting} className="safety__departure hf-paper" data-direction={direction}>
            <h3 className="hf-subheading">{t(`safety.name.${setting}`)}</h3>
            <p className="safety__direction">{t(`safety.differs.${direction}`)}</p>
            <dl className="safety__compared">
              <div>
                <dt>{t("safety.differs.here")}</dt>
                <dd>{meaning(setting, page.settings, t, i18n.language)}</dd>
              </div>
              <div>
                <dt>{t("safety.differs.recommended")}</dt>
                <dd>{meaning(setting, page.defaults, t, i18n.language)}</dd>
              </div>
            </dl>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Rules({ page, names }: { page: SafetyPage; names: readonly SettingName[] }) {
  const { t, i18n } = useTranslation();
  return (
    <dl className="safety__rules">
      {names.map((name) => (
        <div key={name}>
          <dt>{t(`safety.name.${name}`)}</dt>
          <dd>{meaning(name, page.settings, t, i18n.language)}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The countries whose people have stricter settings, and what's stricter for them. */
function Countries({ page: { settings, countries } }: { page: SafetyPage }) {
  const { t, i18n } = useTranslation();
  const listed = countriesIn(i18n.language).filter(({ code }) => countries[code]);
  if (listed.length === 0) return null;
  return (
    <section className="safety__part">
      <h2 className="hf-heading">{t("safety.countries.title")}</h2>
      <p>{t("safety.countries.lead")}</p>
      {listed.map(({ code, name }) => {
        const there = { ...settings, ...countries[code] };
        const names = settingNames.filter((setting) => countries[code]?.[setting] !== undefined);
        return (
          <div key={code}>
            <h3 className="hf-subheading">{name}</h3>
            <dl className="safety__rules">
              {names.map((setting) => (
                <div key={setting}>
                  <dt>{t(`safety.name.${setting}`)}</dt>
                  <dd>{meaning(setting, there, t, i18n.language)}</dd>
                </div>
              ))}
            </dl>
          </div>
        );
      })}
    </section>
  );
}

/** What the operator says about looking after young people, if they've said anything. */
function Safeguarding({ page: { safeguarding: list, settings } }: { page: SafetyPage }) {
  const { t } = useTranslation();
  const offered = settings.audiences.includes("teens-only");
  if (!offered && !list.waived && !list.lead && list.response_hours === null) return null;
  return (
    <section className="safety__part">
      <h2 className="hf-heading">{t("safety.safeguarding.title")}</h2>
      {list.waived ? <p>{t("safety.safeguarding.waived")}</p> : null}
      {list.lead ? <p>{t("safety.safeguarding.lead", { lead: list.lead })}</p> : null}
      {list.response_hours === null ? null : (
        <p>{t("safety.safeguarding.hours", { count: list.response_hours })}</p>
      )}
    </section>
  );
}

/** Who answers for the instance, and what they haven't said. */
function Operator() {
  const { t } = useTranslation();
  const { identity, links } = instance;
  const published = optionalLinks.filter((key) => links[key]);
  const untold = missing();
  return (
    <section className="safety__part">
      <h2 className="hf-heading">{t("safety.who.title")}</h2>
      {identity.operator ? (
        <p>{t("safety.who.operator", { name: identity.name, operator: identity.operator })}</p>
      ) : null}
      {published.length > 0 ? (
        <>
          <p>{t("safety.who.links")}</p>
          <ul className="safety__links">
            {published.map((key) => (
              <li key={key}>
                <a href={safeLink(links[key])}>{t(`footer.${key}`)}</a>
              </li>
            ))}
          </ul>
        </>
      ) : null}
      {untold.length > 0 ? (
        <>
          <p>{t("safety.who.missing")}</p>
          <ul>
            {untold.map((key) => (
              <li key={key}>{t(`safety.who.missingItem.${key}`)}</li>
            ))}
          </ul>
        </>
      ) : null}
    </section>
  );
}
