import { Link, useSearch } from "@tanstack/react-router";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { textOf, usePacks } from "../game/library";
import { titleIn } from "../game/wording";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import { sendReport } from "./api";
import type { Category } from "./generated/protocol";
import { ReportForm } from "./ReportForm";

const categories: readonly Category[] = [
  "intimate-images",
  "child-safety",
  "threats",
  "identity-harassment",
  "abuse",
  "underage",
  "spam",
  "cheating",
  "content-policy",
  "other",
];

/** The pack an address says a report is about, by its fingerprint. */
export const packInSearch = ({ pack }: Record<string, unknown>): { pack?: string } =>
  typeof pack === "string" ? { pack } : {};

/** Reporting something from outside a room, with or without an account. */
export function ReportScreen() {
  const { t, i18n } = useTranslation();
  const { pack } = packInSearch(useSearch({ strict: false }));
  usePacks(pack === undefined ? [] : [pack]);
  const words = pack === undefined ? undefined : textOf(pack);
  const packName = words && titleIn(words, "pack-name", i18n.language);
  const id = useId();
  usePageTitle(t("report.title"));
  const [place, setPlace] = useState("");
  const [contact, setContact] = useState("");
  const line = (name: "place" | "contact", value: string, set: (value: string) => void) => (
    <div className="board__field">
      <label htmlFor={`${id}-${name}`}>{t(`report.${name}.label`)}</label>
      <p id={`${id}-${name}-help`} className="hf-small board__muted">
        {t(`report.${name}.help`)}
      </p>
      <input
        id={`${id}-${name}`}
        value={value}
        maxLength={300}
        autoComplete={name === "contact" ? "email" : "off"}
        aria-describedby={`${id}-${name}-help`}
        onChange={(event) => set(event.target.value)}
      />
    </div>
  );
  return (
    <div className="board">
      <h1 className="hf-title">{t("report.title")}</h1>
      <p>{t("report.lead", { name: instance.identity.name })}</p>
      {pack === undefined ? null : (
        <p>
          {packName === undefined ? t("report.unnamedPack") : t("report.pack", { name: packName })}
        </p>
      )}
      <ReportForm
        categories={categories}
        most={4000}
        needsWords
        send={(category, words) => {
          const given = { place: place.trim(), contact: contact.trim() };
          return sendReport({
            category,
            words,
            ...(pack === undefined ? {} : { pack }),
            ...(given.place ? { place: given.place } : {}),
            ...(given.contact ? { contact: given.contact } : {}),
          });
        }}
        after={
          <>
            {pack === undefined ? line("place", place, setPlace) : null}
            {line("contact", contact, setContact)}
          </>
        }
      >
        <div className="board__buttons">
          <Link to="/" className="hf-button hf-button--secondary">
            {t("nav.home")}
          </Link>
        </div>
      </ReportForm>
    </div>
  );
}
