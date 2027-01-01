import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchKudos } from "../account/api";
import type { KudosCount } from "../account/generated/protocol";

/** What the signed-in account was thanked for after games, by how many people, and never by whom (ADR 0128). */
export function Thanks() {
  const { t } = useTranslation();
  const [kudos, setKudos] = useState<KudosCount[]>();
  useEffect(() => {
    let live = true;
    void fetchKudos().then((answer) => {
      if (live && answer.ok) setKudos(answer.value);
    });
    return () => {
      live = false;
    };
  }, []);
  if (!kudos) return null;
  return (
    <section className="profile__photo" aria-labelledby="profile-thanks">
      <h2 id="profile-thanks" className="hf-subheading">
        {t("thank.yours.title")}
      </h2>
      <p>{t(kudos.length > 0 ? "thank.yours.lead" : "thank.yours.none")}</p>
      {kudos.length > 0 ? (
        <ul>
          {kudos.map(({ kind, count }) => (
            <li key={kind}>{t("thank.yours.each", { kind: t(`thank.kind.${kind}`), count })}</li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
