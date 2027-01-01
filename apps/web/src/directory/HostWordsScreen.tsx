import { Button } from "@hushfire/ui";
import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { Answer } from "../spaces/api";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { fetchHostWords, writeHostWords } from "./api";
import type { HostWords, OwnHostWords } from "./generated/protocol";
import { NoDirectory } from "./NoDirectory";
import "../board/board.css";

/** How much someone can write, as the server has it. */
const MOST = 500;
const LINKS = 3;

/** What's at `/spaces/$space/host`: what someone who runs games in a space says about themselves there. */
export function HostWordsRoute() {
  const space = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  if (instance.rooms.online !== "public") return <NoDirectory />;
  return <HostWordsScreen key={space} space={space} />;
}

function HostWordsScreen({ space }: { space: string }) {
  const { t } = useTranslation();
  const [found, setFound] = useState<Answer<OwnHostWords>>();
  const load = useCallback(() => {
    void fetchHostWords(space).then(setFound);
  }, [space]);
  useEffect(load, [load]);
  usePageTitle(t("directory.host.own.title"));
  return (
    <div className="board">
      <p>
        <Link to="/spaces/$space" params={{ space }}>
          {t("directory.host.own.back")}
        </Link>
      </p>
      <h1 className="hf-title">{t("directory.host.own.title")}</h1>
      <p>{t("directory.host.own.lead")}</p>
      {found?.ok ? (
        <Form space={space} was={found.value} />
      ) : found ? (
        <SpaceProblem reason={found.reason} onRetry={load} />
      ) : (
        <p role="status">{t("spaces.loading")}</p>
      )}
    </div>
  );
}

function Form({ space, was }: { space: string; was: OwnHostWords }) {
  const { t } = useTranslation();
  const id = useId();
  const [words, setWords] = useState<HostWords>(() => ({
    about: was.words.about,
    links: Array.from({ length: LINKS }, (_, n) => was.words.links[n] ?? ""),
  }));
  const [said, setSaid] = useState<"saved" | SpaceRefused>();
  const change = (to: Partial<HostWords>) => {
    setSaid(undefined);
    setWords({ ...words, ...to });
  };
  const save = () => {
    setSaid(undefined);
    void writeHostWords(space, words).then((answer) =>
      setSaid(answer.ok ? "saved" : answer.reason),
    );
  };
  return (
    <form
      className="board__start"
      onSubmit={(event) => {
        event.preventDefault();
        save();
      }}
    >
      {was.hidden && said !== "saved" ? <p>{t("directory.host.own.hidden")}</p> : null}
      <div className="board__field">
        <label htmlFor={`${id}-about`}>{t("directory.host.own.about")}</label>
        <p id={`${id}-help`} className="hf-small board__muted">
          {t("directory.host.own.aboutHelp", { count: MOST })}
        </p>
        <textarea
          id={`${id}-about`}
          rows={5}
          maxLength={MOST}
          value={words.about}
          aria-describedby={`${id}-help`}
          onChange={(event) => change({ about: event.target.value })}
        />
      </div>
      <fieldset className="room__run-by">
        <legend className="hf-label">{t("directory.host.links")}</legend>
        <p id={`${id}-links`} className="hf-small board__muted">
          {t("directory.host.own.linksHelp")}
        </p>
        {words.links.map((link, n) => (
          <div key={n} className="board__field">
            <label htmlFor={`${id}-link-${n}`}>
              {t("directory.host.own.link", { number: n + 1 })}
            </label>
            <input
              id={`${id}-link-${n}`}
              inputMode="url"
              autoComplete="off"
              spellCheck={false}
              maxLength={200}
              value={link}
              aria-describedby={`${id}-links`}
              onChange={(event) =>
                change({
                  links: words.links.map((one, at) => (at === n ? event.target.value : one)),
                })
              }
            />
          </div>
        ))}
      </fieldset>
      {said && said !== "saved" ? (
        <p role="alert" className="board__problem">
          {t(said === "name-blocked" ? "directory.host.own.blocked" : `spaces.problem.${said}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("directory.host.own.save")}
        </Button>
      </div>
      <p role="status">{said === "saved" ? t("directory.host.own.saved") : ""}</p>
    </form>
  );
}
