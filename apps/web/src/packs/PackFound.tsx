import type { TFunction } from "i18next";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { titleIn } from "../game/wording";
import type { PackRefused, PackReport } from "./generated/protocol";
import { PackFacts } from "./PackFacts";

/** What a pack that was checked is called in someone's language. */
export const nameIn = ({ pack, words }: PackReport, language: string): string =>
  (words && titleIn(words.text, "pack-name", language)) ?? pack?.id ?? "";

/** What checking a pack found: what it replaces, why it can't be had, and what it says about itself. */
export function PackFound({ report, inSpace }: { report: PackReport; inSpace: boolean }) {
  const { t, i18n } = useTranslation();
  const { pack, words, installed, refused } = report;
  const titles =
    words?.games.map(({ title }) => titleIn(words.text, title, i18n.language) ?? title) ?? [];
  return (
    <>
      {installed ? <p>{t("packs.replaces", { version: installed })}</p> : null}
      {refused ? <Refusal refused={refused} inSpace={inSpace} /> : null}
      {report.waits ? <p>{t("packs.waits")}</p> : null}
      {report.trusted ? <p>{t("packs.trusted")}</p> : null}
      {pack ? <PackFacts pack={pack} games={titles} /> : null}
      <Pictures report={report} inSpace={inSpace} />
      <Problems report={report} />
    </>
  );
}

function Refusal({ refused, inSpace }: { refused: PackRefused; inSpace: boolean }) {
  const { t } = useTranslation();
  return (
    <>
      <p role="alert" className="board__problem">
        {sayRefused(t, refused, inSpace)}
      </p>
      {refused.why === "words" ? (
        <ul>
          {refused.texts.map((text, at) => (
            <li key={at}>{text}</li>
          ))}
        </ul>
      ) : null}
      {refused.why === "understated" ? (
        <ul lang="en">
          {refused.because.map((change) => (
            <li key={change}>{change}</li>
          ))}
        </ul>
      ) : null}
    </>
  );
}

function sayRefused(t: TFunction, refused: PackRefused, inSpace: boolean): string {
  switch (refused.why) {
    case "game-taken":
      return t("packs.refused.game-taken", { game: refused.game });
    case "long-name":
      return t("packs.refused.long-name", { setup: refused.setup });
    case "licence":
      return t(inSpace ? "packs.refused.licence_place" : "packs.refused.licence", {
        licence: refused.licence,
      });
    case "name-taken":
      return t(inSpace ? "packs.refused.name-taken_place" : "packs.refused.name-taken");
    case "understated":
      return t(`packs.refused.understated_${refused.needed}`);
    default:
      return t(`packs.refused.${refused.why}`);
  }
}

/** A pack's pictures, for an operator to look at. A space's are never shown, so its pack says so instead. */
function Pictures({ report, inSpace }: { report: PackReport; inSpace: boolean }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const { words, pictures } = report;
  if (inSpace) return words?.pictures ? <p>{t("packs.pictures.unseen")}</p> : null;
  if (!words || pictures.length === 0) return null;
  return (
    <>
      <h4 id={id} className="hf-subheading">
        {t("packs.pictures.title")}
      </h4>
      <p>{t("packs.pictures.look")}</p>
      <ul className="packs__pictures" aria-labelledby={id}>
        {pictures.map(({ name, address }) => {
          const said = titleIn(words.text, `art-${name.replace(/\.[a-z]+$/, "")}`, i18n.language);
          return (
            <li key={name}>
              {/* The words beside it are its description. */}
              <img src={address} alt="" />
              <span>{said ?? name}</span>
            </li>
          );
        })}
      </ul>
    </>
  );
}

/** What the compiler found, for the pack's author. It speaks English only. */
function Problems({ report }: { report: PackReport }) {
  const { t } = useTranslation();
  const id = useId();
  if (report.problems.length === 0) return null;
  return (
    <>
      <h4 id={id} className="hf-subheading">
        {t(report.refused ? "packs.problems" : "packs.warnings")}
      </h4>
      <ul className="console__list" aria-labelledby={id}>
        {report.problems.map(({ stops, file, line, says }, at) => (
          <li key={at}>
            <strong>{t(stops ? "packs.stops" : "packs.warning")}</strong>{" "}
            {file ? (
              <code>{line === null ? file : t("packs.place", { file, line: String(line) })}</code>
            ) : null}
            <span lang="en" className="console__more">
              {says}
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}
