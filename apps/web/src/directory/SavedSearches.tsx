import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { LinkToShare } from "../shared/LinkToShare";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { Sure } from "../spaces/Sure";
import { actOnSearch, fetchSearches, linkSearch, saveSearch, tellOfSearch } from "./api";
import { chosen, utcOffset, wantedIn, type Choices } from "./choices";
import type { SavedSearch } from "./generated/protocol";
import { Field } from "./ListingFields";

const MOST_IN_NAME = 40;
/** As many new games as the server counts. */
const MOST_NEW = 50;

interface SavedSearchesProps {
  /** What's shown now, which can be saved. */
  choices: Choices;
  onUse: (choices: Choices) => void;
}

/** The searches someone saved, with what's new in each, and saving another. */
export function SavedSearches({ choices, onUse }: SavedSearchesProps) {
  const { t } = useTranslation();
  const id = useId();
  const [searches, setSearches] = useState<SavedSearch[]>([]);
  const [problem, setProblem] = useState<SpaceRefused>();
  const alert = useRef<HTMLParagraphElement>(null);
  // Nothing is said if they can't be fetched: the games below say what's wrong, and matter more.
  const load = useCallback(
    () =>
      fetchSearches().then((answer) => {
        if (answer.ok) setSearches(answer.value);
      }),
    [],
  );
  useEffect(() => void load(), [load]);
  useEffect(() => {
    if (problem) alert.current?.focus();
  }, [problem]);

  /** Does something to them, then shows what there is now. Returns whether it was done. */
  const change = async (doing: Promise<{ ok: true } | { ok: false; reason: SpaceRefused }>) => {
    const answer = await doing;
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) await load();
    return answer.ok;
  };
  const use = (search: SavedSearch) => {
    onUse(search.wanted);
    void change(actOnSearch(search.id, "seen"));
    setSearches((all) => all.map((one) => (one.id === search.id ? { ...one, new: 0 } : one)));
  };

  const saves = chosen(choices);
  if (searches.length === 0 && !saves) return null;
  return (
    <section className="directory__saved" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("directory.saved.title")}
      </h2>
      {problem ? (
        <p ref={alert} role="alert" tabIndex={-1} className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      {searches.length > 0 ? (
        <ul>
          {searches.map((search) => (
            <Saved
              key={search.id}
              search={search}
              onUse={() => use(search)}
              onChange={change}
              onProblem={setProblem}
            />
          ))}
        </ul>
      ) : null}
      {saves ? (
        <SaveThis
          onSave={(name) =>
            change(saveSearch({ name, wanted: wantedIn(choices), utc_offset: utcOffset() }))
          }
        />
      ) : null}
    </section>
  );
}

interface SavedProps {
  search: SavedSearch;
  onUse: () => void;
  onChange: (
    doing: Promise<{ ok: true } | { ok: false; reason: SpaceRefused }>,
  ) => Promise<boolean>;
  onProblem: (problem: SpaceRefused) => void;
}

function Saved({ search, onUse, onChange, onProblem }: SavedProps) {
  const { t } = useTranslation();
  const [link, setLink] = useState<string>();
  const makeLink = async () => {
    const answer = await linkSearch(search.id);
    if (answer.ok) setLink(new URL(answer.value.path, window.location.origin).href);
    else onProblem(answer.reason);
    if (answer.ok) await onChange(Promise.resolve(answer));
  };
  const stop = async () => {
    if (await onChange(actOnSearch(search.id, "unlink"))) setLink(undefined);
  };
  return (
    <li>
      <div className="board__buttons">
        <Button onClick={onUse}>{t("directory.saved.show", { name: search.name })}</Button>
        <p>
          {t(search.new >= MOST_NEW ? "directory.saved.newMost" : "directory.saved.new", {
            count: search.new,
          })}
        </p>
      </div>
      <details className="board__more">
        <summary>{t("directory.saved.more")}</summary>
        <label className="board__check">
          <input
            type="checkbox"
            checked={search.tells}
            onChange={(event) => void onChange(tellOfSearch(search.id, event.target.checked))}
          />
          <span>{t("directory.saved.tells")}</span>
        </label>
        {link ? (
          <LinkToShare
            url={link}
            label={t("directory.saved.linkIs")}
            help={t("directory.saved.linkHelp")}
          />
        ) : (
          <p>{t("directory.saved.linkHelp")}</p>
        )}
        {search.linked ? <p>{t("directory.saved.relinkHelp")}</p> : null}
        <div className="board__buttons">
          <Button onClick={() => void makeLink()}>
            {t(search.linked ? "directory.saved.relink" : "directory.saved.link")}
          </Button>
          {search.linked ? (
            <Button onClick={() => void stop()}>{t("directory.saved.unlink")}</Button>
          ) : null}
        </div>
        <Sure
          lead={t("directory.saved.removeLead")}
          ask={t("directory.saved.remove")}
          sure={t("directory.saved.removeSure")}
          onSure={() => void onChange(actOnSearch(search.id, "remove"))}
        />
      </details>
    </li>
  );
}

/** Saving what's chosen now, under a name. */
function SaveThis({ onSave }: { onSave: (name: string) => Promise<boolean> }) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState("");
  return (
    <form
      className="board__start"
      onSubmit={(event) => {
        event.preventDefault();
        void onSave(name).then((saved) => {
          if (saved) setName("");
        });
      }}
    >
      <Field id={id} label={t("directory.saved.name")} help={t("directory.saved.nameHelp")}>
        <input
          id={id}
          required
          value={name}
          maxLength={MOST_IN_NAME}
          autoComplete="off"
          aria-describedby={`${id}-help`}
          onChange={(event) => setName(event.target.value)}
        />
      </Field>
      <div className="board__buttons">
        <Button type="submit">{t("directory.saved.save")}</Button>
      </div>
    </form>
  );
}
