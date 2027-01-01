import { Button, useAnnounce } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchWords } from "../moderation/api";
import type { StatementWords } from "../moderation/generated/protocol";
import { RuleChoice } from "../moderation/RuleAndLength";
import { wordsFor } from "../moderation/words";
import { usePageTitle } from "../shared/usePageTitle";
import { changeWords } from "./api";
import type { Category, ConsoleRefused, MeasureKind } from "./generated/protocol";
import { Problem } from "./Problem";
import "../board/board.css";
import "./console.css";

/** The most characters a reason can have. */
const MOST = 1000;

/** What someone is sent a statement for. */
const kinds: readonly MeasureKind[] = [
  "warning",
  "mute-chat",
  "mute-voice",
  "remove-voice",
  "remove-from-game",
  "ban",
  "protective-hold",
  "remove-message",
  "hide-listing",
  "hide-host",
  "hide-setup",
  "unpublish-pack",
  "force-rename",
  "lock-room",
  "remove-photo",
];

/** Where an operator changes the words moderators can start a statement of reasons from (ADR 0176). */
export function WordsScreen() {
  const { t, i18n } = useTranslation();
  usePageTitle(t("console.words.title"));
  const { language } = i18n;
  const [saved, setSaved] = useState<StatementWords[]>();
  const [problem, setProblem] = useState<ConsoleRefused>();

  const take = useCallback((answer: Awaited<ReturnType<typeof fetchWords>>) => {
    if (answer.ok) setSaved(answer.value);
    else setProblem(answer.reason === "signed-out" ? "signed-out" : "unavailable");
  }, []);
  useEffect(() => {
    let live = true;
    void fetchWords(language).then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [language, take]);

  return (
    <div className="board">
      <h1 className="hf-title">{t("console.words.title")}</h1>
      <p>{t("console.words.lead")}</p>
      {problem ? (
        <Problem
          reason={problem}
          onRetry={() => {
            setProblem(undefined);
            void fetchWords(language).then(take);
          }}
        />
      ) : saved ? (
        <Words saved={saved} onChanged={async () => take(await fetchWords(language))} />
      ) : (
        <p role="status">{t("console.loading")}</p>
      )}
      <p>
        <Link to="/console" className="console__link">
          {t("console.back")}
        </Link>
      </p>
    </div>
  );
}

interface WordsProps {
  saved: StatementWords[];
  onChanged: () => Promise<void>;
}

function Words({ saved, onChanged }: WordsProps) {
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  const [kind, setKind] = useState<MeasureKind | null>(null);
  const [rule, setRule] = useState<Category>("abuse");
  // What they've written, until it's saved or they look at another.
  const [draft, setDraft] = useState<string>();
  const [refused, setRefused] = useState<ConsoleRefused>();
  const found = wordsFor(saved, kind, rule);
  const now = "words" in found ? found.words : t(found.key);
  const changed = saved.some((one) => one.kind === kind && one.rule === rule);
  const look = (change: () => void) => {
    change();
    setDraft(undefined);
    setRefused(undefined);
  };
  const send = async (words: string | null) => {
    const answer = await changeWords({ language: i18n.language, kind, rule, words });
    if (!answer.ok) {
      setRefused(answer.refusal.reason);
      return;
    }
    await onChanged();
    look(() => announce(t(words === null ? "console.words.undone" : "console.words.saved")));
  };
  return (
    <form
      className="board__start"
      onSubmit={(event) => {
        event.preventDefault();
        if (draft?.trim()) void send(draft.trim());
      }}
    >
      <RuleChoice value={rule} onChange={(next) => look(() => setRule(next))} />
      <div className="board__field">
        <label htmlFor={`${id}-kind`}>{t("console.words.kind")}</label>
        <select
          id={`${id}-kind`}
          value={kind ?? ""}
          onChange={(event) =>
            look(() => setKind(kinds.find((one) => one === event.target.value) ?? null))
          }
        >
          <option value="">{t("console.words.any")}</option>
          {kinds.map((one) => (
            <option key={one} value={one}>
              {t(`moderation.measure.${one}`)}
            </option>
          ))}
        </select>
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-words`}>{t("console.words.words")}</label>
        <p id={`${id}-help`} className="hf-small board__muted">
          {t(changed ? "console.words.yours" : "console.words.ours")}
        </p>
        <textarea
          id={`${id}-words`}
          rows={4}
          maxLength={MOST}
          value={draft ?? now}
          aria-describedby={`${id}-help`}
          onChange={(event) => setDraft(event.target.value)}
        />
      </div>
      {refused ? (
        <p role="alert" className="board__problem">
          {t(`console.problem.${refused}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("console.words.save")}
        </Button>
        {changed ? (
          <Button onClick={() => void send(null)}>{t("console.words.undo")}</Button>
        ) : null}
      </div>
    </form>
  );
}
