import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { useWhen } from "../shared/useWhen";
import { announce, fetchNotices, planRestart, type Answer } from "./api";
import type { ConsoleRefused, Notices } from "./generated/protocol";
import { Problem } from "./Problem";
import "../board/board.css";
import "./console.css";

/** How long an announcement can be up, in hours. Empty is until it's removed. */
const LENGTHS = ["1", "24", "72", "168", ""] as const;
/** How far ahead a restart can be, in minutes. */
const TIMES = [5, 10, 15, 30, 60, 120] as const;
/** The most characters an announcement can have. */
const MOST = 280;

/** What was read, and the restart's time by this device's clock, in seconds since 1970. */
interface Read {
  announcement: Notices["announcement"];
  restart: number | null;
}

/** Where an operator tells everyone something, or warns them of a restart. */
export function NoticesScreen() {
  const { t } = useTranslation();
  usePageTitle(t("console.notices.title"));
  const [read, setRead] = useState<Read>();
  const [unseen, setUnseen] = useState<ConsoleRefused>();

  const take = useCallback((answer: Answer<Notices>) => {
    setUnseen(answer.ok ? undefined : answer.refusal.reason);
    if (!answer.ok) return;
    const { announcement, restart } = answer.value;
    setRead({ announcement, restart: restart && Date.now() / 1000 + restart.seconds });
  }, []);
  useEffect(() => {
    let live = true;
    void fetchNotices().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  /** Sends a change, and returns why it wasn't made, if it wasn't. */
  const send = async (change: Promise<Answer<null>>) => {
    const answer = await change;
    if (!answer.ok) return answer.refusal.reason;
    take(await fetchNotices());
    return undefined;
  };

  return (
    <div className="board">
      <h1 className="hf-title">{t("console.notices.title")}</h1>
      <p>{t("console.notices.lead")}</p>
      {unseen ? (
        <Problem reason={unseen} onRetry={() => void fetchNotices().then(take)} />
      ) : read ? (
        <>
          <AnnouncementPart now={read.announcement} send={send} />
          <RestartPart at={read.restart} send={send} />
          <div className="board__buttons">
            <Link to="/console" className="hf-button hf-button--secondary">
              {t("console.back")}
            </Link>
          </div>
        </>
      ) : (
        <p role="status">{t("console.loading")}</p>
      )}
    </div>
  );
}

type Send = (change: Promise<Answer<null>>) => Promise<ConsoleRefused | undefined>;

/** Sends one change at a time, and keeps what became of it. */
function useChange(send: Send) {
  const { t } = useTranslation();
  const [problem, setProblem] = useState<string>();
  const [done, setDone] = useState("");
  const heading = useRef<HTMLHeadingElement>(null);
  const busy = useRef(false);
  const change = async (ask: () => Promise<Answer<null>>, said: string) => {
    if (busy.current) return false;
    busy.current = true;
    setProblem(undefined);
    setDone("");
    const refused = await send(ask());
    if (refused) setProblem(t(`console.problem.${refused}`));
    else setDone(said);
    busy.current = false;
    return !refused;
  };
  const wrong = (why: string) => {
    setDone("");
    setProblem(why);
  };
  /** Takes the notice away. The button that did it goes too, so the focus moves to the heading. */
  const remove = (ask: () => Promise<Answer<null>>, said: string) => {
    void change(ask, said).then((gone) => {
      if (gone) heading.current?.focus();
    });
  };
  return { problem, done, heading, change, wrong, remove };
}

function AnnouncementPart({ now, send }: { now: Notices["announcement"]; send: Send }) {
  const { t } = useTranslation();
  const when = useWhen();
  const id = useId();
  const { problem, done, heading, change, wrong, remove } = useChange(send);
  const [words, setWords] = useState("");
  const [hours, setHours] = useState<(typeof LENGTHS)[number]>("");

  const post = async () => {
    if (!words.trim()) {
      wrong(t("console.problem.no-words"));
      return;
    }
    const what = { words: words.trim(), hours: hours === "" ? null : Number(hours) };
    if (await change(() => announce(what), t("console.notices.posted"))) setWords("");
  };
  return (
    <section aria-labelledby={`${id}-title`} className="console__part">
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1} className="hf-heading">
        {t("console.notices.announcement")}
      </h2>
      {now ? (
        <Current
          remove={t("console.notices.remove")}
          onRemove={() =>
            remove(() => announce({ words: null, hours: null }), t("console.notices.removed"))
          }
        >
          <strong>{now.words}</strong>
          <span className="console__more">
            {now.ends === null
              ? t("console.notices.noEnd")
              : t("console.notices.ends", { when: when(now.ends) })}
          </span>
        </Current>
      ) : (
        <p>{t("console.notices.none")}</p>
      )}
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void post();
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-words`}>{t("console.notices.words")}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("console.notices.wordsHelp", { count: MOST })}
          </p>
          <textarea
            id={`${id}-words`}
            rows={3}
            maxLength={MOST}
            required
            value={words}
            aria-invalid={problem !== undefined}
            aria-describedby={`${id}-help${problem ? ` ${id}-problem` : ""}`}
            onChange={(event) => setWords(event.target.value)}
          />
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-hours`}>{t("console.notices.howLong")}</label>
          <select
            id={`${id}-hours`}
            value={hours}
            onChange={(event) => setHours(event.target.value as (typeof LENGTHS)[number])}
          >
            {LENGTHS.map((length) => (
              <option key={length} value={length}>
                {t(`console.notices.length.${length === "" ? "removed" : length}`)}
              </option>
            ))}
          </select>
        </div>
        <Became id={`${id}-problem`} problem={problem} done={done} />
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t("console.notices.post")}
          </Button>
        </div>
      </form>
    </section>
  );
}

function RestartPart({ at, send }: { at: number | null; send: Send }) {
  const { t } = useTranslation();
  const when = useWhen();
  const id = useId();
  const { problem, done, heading, change, remove } = useChange(send);
  const [minutes, setMinutes] = useState(10);
  const said = t(at === null ? "console.notices.warned" : "console.notices.moved");
  return (
    <section aria-labelledby={`${id}-title`} className="console__part">
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1} className="hf-heading">
        {t("console.notices.restart")}
      </h2>
      <p>{t("console.notices.restartLead")}</p>
      {at === null ? (
        <p>{t("console.notices.noRestart")}</p>
      ) : (
        <Current
          remove={t("console.notices.callOff")}
          onRemove={() =>
            remove(() => planRestart({ minutes: null }), t("console.notices.calledOff"))
          }
        >
          <strong>{when(at)}</strong>
        </Current>
      )}
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void change(() => planRestart({ minutes }), said);
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-minutes`}>{t("console.notices.when")}</label>
          <select
            id={`${id}-minutes`}
            value={minutes}
            onChange={(event) => setMinutes(Number(event.target.value))}
          >
            {TIMES.map((time) => (
              <option key={time} value={time}>
                {t("console.notices.in", { count: time })}
              </option>
            ))}
          </select>
        </div>
        <Became id={`${id}-problem`} problem={problem} done={done} />
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t(at === null ? "console.notices.warn" : "console.notices.move")}
          </Button>
        </div>
      </form>
    </section>
  );
}

interface CurrentProps {
  children: ReactNode;
  /** What the button that takes it away says. */
  remove: string;
  onRemove: () => void;
}

/** What everyone is told now, and a way to stop. */
function Current({ children, remove, onRemove }: CurrentProps) {
  return (
    <div className="console__now">
      <p className="console__who">{children}</p>
      <Button onClick={onRemove}>{remove}</Button>
    </div>
  );
}

interface BecameProps {
  id: string;
  problem: string | undefined;
  done: string;
}

/** What became of a change. */
function Became({ id, problem, done }: BecameProps) {
  return (
    <>
      {problem ? (
        <p id={id} role="alert" className="board__problem">
          {problem}
        </p>
      ) : null}
      <p role="status">{done}</p>
    </>
  );
}
