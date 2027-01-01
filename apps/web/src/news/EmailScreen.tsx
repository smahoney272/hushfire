import { Button } from "@hushfire/ui";
import { Link, useLocation } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import type {
  NewsByEmail,
  NewsChoices,
  NewsWay,
  Pace,
  Paces,
} from "../directory/generated/protocol";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { chooseNews, fetchNewsChoices, stopNews } from "./api";
import "../board/board.css";
import "../directory/directory.css";
import "./news.css";

const topics = [
  "seats",
  "answers",
  "invitations",
  "asking",
  "reminders",
  "changes",
  "games",
  "friends",
  "messages",
] as const;
/** What there can be news of here. The rest is about listed games. */
const topicsHere = () =>
  instance.rooms.online === "public" ? topics : (["friends", "messages"] as const);
const paces: readonly Pace[] = ["at-once", "daily", "never"];
const hours = Array.from({ length: 24 }, (_, hour) => hour);
/** What quiet hours are before they're changed. */
const usual = { from: 22, until: 8 };

/** What's at `/news/email`: which news someone is sent, and where. A message's own link to it can stop them all. */
export function NewsEmailScreen() {
  const { t } = useTranslation();
  usePageTitle(t("news.email.title"));
  const { state } = useAccount();
  const key = useLocation({ select: (location) => location.hash });
  const [stops, setStops] = useState(0);
  return (
    <div className="directory">
      <header>
        <h1 className="hf-moment">{t("news.email.title")}</h1>
      </header>
      {key ? <Stop key={key} secret={key} onStop={() => setStops((times) => times + 1)} /> : null}
      {state.status === "signed-in" ? (
        // What they had chosen has changed if they stopped it here.
        <Choices key={stops} />
      ) : state.status === "loading" ? (
        <p role="status">{t("news.loading")}</p>
      ) : (
        <>
          <p>{t("news.email.signIn")}</p>
          <div className="board__buttons">
            <Link to="/sign-in" className="hf-button hf-button--secondary">
              {t("nav.signIn")}
            </Link>
          </div>
        </>
      )}
    </div>
  );
}

/** Stops every message with what the link in one of them says, signed in or not. */
function Stop({ secret, onStop }: { secret: string; onStop: () => void }) {
  const { t } = useTranslation();
  const [done, setDone] = useState<"stopped" | "failed">();
  return (
    <section className="news__part" aria-label={t("news.email.stopTitle")}>
      <h2 className="hf-heading">{t("news.email.stopTitle")}</h2>
      {done === "stopped" ? null : (
        <div className="board__buttons">
          <Button
            variant="primary"
            onClick={() =>
              void stopNews(secret).then((answer) => {
                setDone(answer.ok ? "stopped" : "failed");
                if (answer.ok) onStop();
              })
            }
          >
            {t("news.email.stop")}
          </Button>
        </div>
      )}
      <p role="status">{done ? t(`news.email.${done}`) : ""}</p>
    </section>
  );
}

function Choices() {
  const { t } = useTranslation();
  const [now, setNow] = useState<NewsByEmail>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const look = useCallback(() => {
    void fetchNewsChoices().then((answer) => {
      setProblem(answer.ok ? undefined : answer.reason);
      if (answer.ok) setNow(answer.value);
    });
  }, []);
  useEffect(look, [look]);
  if (problem) return <SpaceProblem reason={problem} onRetry={look} />;
  if (!now) return <p role="status">{t("news.loading")}</p>;
  if (!now.sends && now.discord === null) return <p>{t("news.email.off")}</p>;
  if (waysOf(now).length === 0) {
    return (
      <>
        {now.sends ? <p>{t("news.email.noAddress")}</p> : null}
        {now.discord === null ? null : <p>{t("news.email.noDiscord")}</p>}
        <div className="board__buttons">
          <Link to="/account" className="hf-button hf-button--secondary">
            {t("nav.account")}
          </Link>
        </div>
      </>
    );
  }
  return <Form now={now} />;
}

/** Where news can go for them. */
const waysOf = ({ sends, address, discord }: NewsByEmail): NewsWay[] => [
  ...(sends && address !== null ? (["email"] as const) : []),
  ...(discord ? (["discord"] as const) : []),
];

interface WhereProps {
  now: NewsByEmail;
  way: NewsWay;
  onWay: (way: NewsWay) => void;
}

/** Choosing where it goes, or saying so if there's only one place. */
function Where({ now, way, onWay }: WhereProps) {
  const { t } = useTranslation();
  const name = useId();
  const ways = waysOf(now);
  const address = now.address ?? "";
  if (ways.length === 1 && way === ways[0]) {
    return (
      <>
        <p>{t(`news.email.lead.${way}`, { address })}</p>
        {way === "discord" ? <p>{t("news.email.discordHelp")}</p> : null}
      </>
    );
  }
  return (
    <>
      <p>{t("news.email.lead.any")}</p>
      <fieldset className="room__run-by" aria-describedby={`${name}-help`}>
        <legend className="hf-label">{t("news.email.way.legend")}</legend>
        {ways.map((each) => (
          <label key={each} className="board__check">
            <input type="radio" name={name} checked={way === each} onChange={() => onWay(each)} />
            <span>{t(`news.email.way.${each}`, { address })}</span>
          </label>
        ))}
        <p id={`${name}-help`} className="hf-small board__muted">
          {t("news.email.discordHelp")}
        </p>
      </fieldset>
    </>
  );
}

/** What someone wants, to change and save. */
function Form({ now }: { now: NewsByEmail }) {
  const chosen: NewsChoices = now.choices;
  const { t, i18n } = useTranslation();
  const id = useId();
  const [wanted, setWanted] = useState<Paces>(chosen.paces);
  const [quiet, setQuiet] = useState(chosen.quiet);
  // What they chose may have gone from their account since. Then it's whatever they still have.
  const ways = waysOf(now);
  const [way, setWay] = useState(ways.includes(chosen.way) ? chosen.way : (ways[0] ?? "email"));
  const [refused, setRefused] = useState(now.refused);
  const [said, setSaid] = useState<"saved" | SpaceRefused>();
  // Whoever has moved since they last chose is asked for nothing: this device knows.
  const { timeZone } = Intl.DateTimeFormat().resolvedOptions();
  const clock = new Intl.DateTimeFormat(i18n.language, { timeStyle: "short", timeZone: "UTC" });
  const save = () => {
    setSaid(undefined);
    void chooseNews({ paces: wanted, quiet, zone: timeZone, way }).then((answer) => {
      setSaid(answer.ok ? "saved" : answer.reason);
      if (answer.ok) setRefused(false);
    });
  };
  const hour = (which: "from" | "until") => (
    <div className="board__field">
      <label htmlFor={`${id}-${which}`}>{t(`news.email.quiet.${which}`)}</label>
      <select
        id={`${id}-${which}`}
        value={quiet?.[which]}
        onChange={(event) => setQuiet({ ...(quiet ?? usual), [which]: Number(event.target.value) })}
      >
        {hours.map((each) => (
          <option key={each} value={each}>
            {clock.format(each * 60 * 60 * 1000)}
          </option>
        ))}
      </select>
    </div>
  );
  return (
    <form
      className="news__form"
      onSubmit={(event) => {
        event.preventDefault();
        save();
      }}
    >
      {refused ? (
        <p role="alert" className="board__problem">
          {t("news.email.refused")}
        </p>
      ) : null}
      <Where now={now} way={way} onWay={setWay} />
      <section className="news__part">
        <h2 className="hf-heading">{t("news.email.which")}</h2>
        <p className="hf-small board__muted">{t("news.email.whichHelp")}</p>
        <div className="directory__asks">
          {topicsHere().map((topic) => (
            <div key={topic} className="board__field">
              <label htmlFor={`${id}-${topic}`}>{t(`news.email.topic.${topic}`)}</label>
              <select
                id={`${id}-${topic}`}
                value={wanted[topic]}
                onChange={(event) => setWanted({ ...wanted, [topic]: event.target.value as Pace })}
              >
                {paces.map((pace) => (
                  <option key={pace} value={pace}>
                    {t(`news.email.pace.${pace}`)}
                  </option>
                ))}
              </select>
            </div>
          ))}
        </div>
      </section>
      <section className="news__part">
        <h2 className="hf-heading">{t("news.email.quiet.title")}</h2>
        <p id={`${id}-quiet`} className="hf-small board__muted">
          {t("news.email.quiet.help")}
        </p>
        <label className="board__check">
          <input
            type="checkbox"
            checked={quiet !== null}
            aria-describedby={`${id}-quiet`}
            onChange={(event) => setQuiet(event.target.checked ? usual : null)}
          />
          <span>{t("news.email.quiet.on")}</span>
        </label>
        {quiet ? (
          <div className="directory__asks">
            {hour("from")}
            {hour("until")}
          </div>
        ) : null}
      </section>
      {said && said !== "saved" ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${said}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("news.email.save")}
        </Button>
        <Link to="/news" className="hf-button hf-button--secondary">
          {t("news.email.back")}
        </Link>
      </div>
      <p role="status">{said === "saved" ? t("news.email.saved") : ""}</p>
    </form>
  );
}
