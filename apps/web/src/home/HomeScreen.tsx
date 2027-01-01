import { Mark } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useKeptPacks } from "../game/onDevice";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import "./home.css";

const chairs = 9;

/** The welcome screen: a circle of empty chairs around the fire. */
export function HomeScreen() {
  const { t } = useTranslation();
  usePageTitle(t("home.title"));
  useKeptPacks();
  return (
    <div className="home">
      <div className="home__words">
        <p className="hf-label home__eyebrow">{t("home.eyebrow")}</p>
        <h1 className="hf-moment">{t("home.heading")}</h1>
        <p className="hf-body-lg">{t("home.lead")}</p>
        <p className="home__building">
          {t(instance.rooms.online === "off" ? "home.building" : "home.ready")}
        </p>
        <div className="home__actions">
          <Link to="/in-person" className="hf-button hf-button--primary">
            {t("home.inPerson")}
          </Link>
          {instance.rooms.online === "off" ? null : (
            <Link to="/online" className="hf-button hf-button--secondary">
              {t("home.online")}
            </Link>
          )}
          <Link to="/table/sample" className="hf-button hf-button--secondary">
            {t("home.trySample")}
          </Link>
          <Link to="/settings" className="hf-button hf-button--secondary">
            {t("home.settings")}
          </Link>
        </div>
      </div>
      <div className="home__hearth" aria-hidden="true">
        <div className="home__ring">
          {Array.from({ length: chairs }, (_, i) => (
            <span
              key={i}
              className="home__chair"
              style={{ "--angle": `${(360 / chairs) * i - 90}deg` } as React.CSSProperties}
            />
          ))}
          <span className="home__fire">
            <Mark size={72} />
          </span>
        </div>
      </div>
    </div>
  );
}
