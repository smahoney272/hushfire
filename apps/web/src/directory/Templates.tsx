import { Button, useAnnounce } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { gameTitle } from "../game/wording";
import { sendTemplateReport } from "../report/api";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { isAboutName, MOST_IN_A_SPACE_NAME, NameField } from "../spaces/NameField";
import { fetchTemplates, keepTemplate, removeTemplate, type ListingPlace } from "./api";
import type { Keeps, Saying, Template, Templates } from "./generated/protocol";
import { Pick } from "./ListingFields";
import { ReportThing } from "../report/ReportThing";

/** What someone can start a listing from in a place, and fetching it again. Nothing is said if it can't be fetched: they can fill it in themself. */
export function useTemplates(at: ListingPlace | undefined) {
  const [found, setFound] = useState<Templates>({ publishes: false, templates: [] });
  const load = useCallback(
    () =>
      at === undefined
        ? Promise.resolve()
        : fetchTemplates(at).then((answer) => {
            if (answer.ok) setFound(answer.value);
          }),
    [at],
  );
  useEffect(() => void load(), [load]);
  return { ...found, load };
}

interface StartFromProps {
  templates: Template[];
  /** The games that can be listed here. */
  games: readonly string[];
  onUse: (template: Template) => void;
  /** What to do once one has been deleted. */
  onRemove: () => Promise<void>;
}

/** The games someone kept, or that are shared in the space or published for everyone, to fill in a listing from. */
export function StartFrom({ templates, games, onUse, onRemove }: StartFromProps) {
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const said = useRef<HTMLParagraphElement>(null);
  const [words, setWords] = useState("");
  const [problem, setProblem] = useState<SpaceRefused>();
  if (templates.length === 0 && words === "") return null;
  const use = (template: Template) => {
    onUse(template);
    setProblem(undefined);
    const used = t("directory.templates.used", { name: template.name });
    setWords(used);
    announce(used);
  };
  const remove = async ({ id, name }: Template) => {
    const answer = await removeTemplate(id);
    setProblem(answer.ok ? undefined : answer.reason);
    if (!answer.ok) return;
    setWords(t("directory.templates.removed", { name }));
    await onRemove();
    // The button they pressed has gone.
    said.current?.focus();
  };
  const row = (template: Template) => (
    <li key={template.id}>
      <div>
        <strong>{template.name}</strong>
        <p className="hf-small">
          {gameTitle(template.says.game, i18n.language)}
          {template.keeps === "space" ? (
            <>
              {" · "}
              {template.by === null
                ? t("directory.templates.shared")
                : t("directory.templates.by", { name: template.by })}
            </>
          ) : null}
        </p>
        {template.keeps === "everyone" && template.says.about ? <p>{template.says.about}</p> : null}
        {template.hidden ? <p>{t("setups.published.hidden")}</p> : null}
        <div className="board__buttons">
          {games.includes(template.says.game) ? (
            <Button onClick={() => use(template)}>
              {t("directory.templates.use", { name: template.name })}
            </Button>
          ) : (
            <p className="hf-small board__muted">{t("directory.templates.notHere")}</p>
          )}
          {template.removes ? (
            <Button onClick={() => void remove(template)}>
              {t("directory.templates.remove", { name: template.name })}
            </Button>
          ) : null}
        </div>
        {template.keeps === "everyone" && !template.mine ? (
          <ReportThing
            title={t("report.setup.title", { name: template.name })}
            lead={t("report.setup.lead")}
            send={(category, words) => sendTemplateReport(template.id, { category, words })}
          />
        ) : null}
      </div>
    </li>
  );
  const published = templates.filter(({ keeps }) => keeps === "everyone");
  const kept = templates.filter(({ keeps }) => keeps !== "everyone");
  return (
    <div className="setup__fields">
      {kept.length > 0 ? (
        <details className="board__more">
          <summary>{t("directory.templates.title", { count: kept.length })}</summary>
          <ul className="spaces__list">{kept.map(row)}</ul>
        </details>
      ) : null}
      {published.length > 0 ? (
        <details className="board__more">
          <summary>{t("directory.templates.published", { count: published.length })}</summary>
          <ul className="spaces__list">{published.map(row)}</ul>
        </details>
      ) : null}
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <p ref={said} tabIndex={-1}>
        {words}
      </p>
    </div>
  );
}

interface KeepTemplateProps {
  at: ListingPlace;
  /** Whether it can be published for everyone. */
  publishes: boolean;
  /** What the listing says as it's filled in now. */
  says: Saying;
  weeks: number;
  /** What to do once it's kept. */
  onKeep: () => Promise<void>;
}

/** Keeps what a listing says, to start another from. */
export function KeepTemplate({ at, publishes, says, weeks, onKeep }: KeepTemplateProps) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState("");
  const [keeps, setKeeps] = useState<Keeps>("mine");
  const [kept, setKept] = useState("");
  const [problem, setProblem] = useState<SpaceRefused>();
  const keep = async () => {
    setKept("");
    const answer = await keepTemplate(at, { name, says, weeks: weeks || null, keeps });
    setProblem(answer.ok ? undefined : answer.reason);
    if (!answer.ok) return;
    setKept(t("directory.templates.kept", { name }));
    setName("");
    await onKeep();
  };
  return (
    <form
      className="board__start directory__form spaces__part"
      aria-labelledby={`${id}-title`}
      onSubmit={(event) => {
        event.preventDefault();
        void keep();
      }}
    >
      <h2 id={`${id}-title`} className="hf-heading">
        {t("directory.templates.keep")}
      </h2>
      <p>{t("directory.templates.keepLead")}</p>
      <NameField
        label={t("directory.templates.name")}
        help={t("directory.templates.nameHelp")}
        value={name}
        most={MOST_IN_A_SPACE_NAME}
        problem={problem && isAboutName(problem) ? `${id}-problem` : undefined}
        onChange={setName}
      />
      <Pick
        legend={t("directory.templates.who")}
        options={publishes ? ["mine", "space", "everyone"] : ["mine", "space"]}
        chosen={keeps}
        say={(who) => t(`directory.templates.for.${who}`)}
        onChoose={setKeeps}
      />
      {keeps === "everyone" ? <p>{t("directory.templates.publishing")}</p> : null}
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit">{t("directory.templates.go")}</Button>
      </div>
      <p role="status">{kept}</p>
    </form>
  );
}
