import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { MeasureKind } from "../moderation/generated/protocol";
import { useWhen } from "../shared/useWhen";
import type { Can, KeepsFor, Recaps, SpaceRole } from "../spaces/generated/protocol";
import type { Answer } from "./api";
import type { ConsoleRefused, LogEntry, LogPage, LogPerson } from "./generated/protocol";
import { Problem } from "./Problem";
import "./console.css";
import { useList } from "../shared/formats";

interface LogEntriesProps {
  /** Asks for the latest entries, or those before one. It has to stay the same. */
  ask: (before?: number) => Promise<Answer<LogPage>>;
  /** Who can see it, for someone who can't. */
  notAllowed: string;
  /** Whether it's for someone who runs a space, and not for checking the whole site. */
  plain?: boolean;
}

/** Entries of the audit log, a page at a time. */
export function LogEntries({ ask, notAllowed, plain = false }: LogEntriesProps) {
  const { t } = useTranslation();
  const [entries, setEntries] = useState<LogEntry[]>();
  const [earlier, setEarlier] = useState<number | null>(null);
  const [problem, setProblem] = useState<ConsoleRefused>();
  const [reached, setReached] = useState<number>();
  const busy = useRef(false);

  const take = useCallback((answer: Answer<LogPage>) => {
    setProblem(answer.ok ? undefined : answer.refusal.reason);
    if (!answer.ok) return;
    setEntries((had) => [...(had ?? []), ...answer.value.entries]);
    setEarlier(answer.value.earlier);
  }, []);
  useEffect(() => {
    let live = true;
    void ask().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [ask, take]);

  const more = async () => {
    if (busy.current) return;
    busy.current = true;
    const answer = await ask(earlier ?? undefined);
    take(answer);
    // The button moves down the page or goes, so carry on from the first entry it brought.
    if (answer.ok && entries) setReached(answer.value.entries[0]?.number);
    busy.current = false;
  };

  return (
    <>
      {!entries && !problem ? <p role="status">{t("console.loading")}</p> : null}
      {entries?.length === 0 ? <p>{t("console.log.none")}</p> : null}
      {entries && entries.length > 0 ? (
        <ol className="console__list">
          {entries.map((entry) => (
            <li key={entry.number} className="hf-paper console__entry">
              <Entry entry={entry} focus={entry.number === reached} plain={plain} />
            </li>
          ))}
        </ol>
      ) : null}
      {problem ? (
        <Problem reason={problem} onRetry={() => void more()} notAllowed={notAllowed} />
      ) : null}
      {earlier !== null && !problem ? (
        <div className="board__buttons">
          <Button onClick={() => void more()}>{t("console.log.earlier")}</Button>
        </div>
      ) : null}
    </>
  );
}

function Entry({ entry, focus, plain }: { entry: LogEntry; focus: boolean; plain: boolean }) {
  const { t } = useTranslation();
  const when = useWhen();
  const plainly = usePlainly();
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focus) heading.current?.focus();
  }, [focus]);

  const { says } = entry;
  const person = ({ address, name, account, guest, role }: LogPerson) => {
    const known = address ?? name ?? account;
    const who =
      known ??
      (guest === null ? t("console.log.unknown") : t("console.log.guest", { number: guest }));
    return role ? t("console.log.withRole", { who, role: t(`console.role.${role}`) }) : who;
  };
  const told = plain ? plainly : worded;
  const facts = says
    ? ([
        ["by", says.by ? person(says.by) : t("console.log.server")],
        ["group", says.group],
        ["target", says.target ? person(says.target) : null],
        ["thing", says.thing],
        ["before", told(says.before)],
        ["after", told(says.after)],
        ["reason", says.reason],
        // An id helps nobody who runs a space.
        ["case", plain ? null : says.report],
      ] as const)
    : [];
  return (
    <>
      <h2 ref={heading} tabIndex={-1} className="hf-subheading">
        {says ? t(`console.log.action.${says.action}`) : t("console.log.kept")}
      </h2>
      <p className="hf-small board__muted">
        {plain ? null : `${entry.number}. `}
        {when(entry.at)}
      </p>
      {says ? null : <p>{t(plain ? "console.log.keptWhyPlain" : "console.log.keptWhy")}</p>}
      <dl>
        {facts.map(([name, value]) =>
          value ? (
            <div key={name}>
              <dt>{t(`console.log.${name}`)}</dt>
              <dd>{value}</dd>
            </div>
          ) : null,
        )}
      </dl>
    </>
  );
}

/** What was recorded, by name, leaving out what's empty. */
function recorded(value: unknown): [string, unknown][] {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return [];
  return Object.entries(value).filter(([, held]) => held !== null);
}

/** What was recorded, as `name: value`. */
function worded(value: unknown): string | null {
  if (value === null || value === undefined) return null;
  if (typeof value !== "object" || Array.isArray(value)) return JSON.stringify(value);
  return recorded(value)
    .map(([name, held]) => `${name}: ${typeof held === "string" ? held : JSON.stringify(held)}`)
    .join("; ");
}

/** The same in everyday words, for what's done in a space. */
function usePlainly() {
  const { t } = useTranslation();
  const list = useList();
  const when = useWhen();
  const say = ([name, held]: [string, unknown]) => {
    switch (name) {
      case "kind":
        return held === "ban"
          ? t("console.log.ban")
          : t(`moderation.measure.${held as MeasureKind}`);
      case "ends":
        return t("moderation.statement.ends", { when: when(held as number) });
      case "roles": {
        const roles = held as SpaceRole[];
        if (roles.length === 0) return t("console.log.noRole");
        return list(
          roles.map((role) => t(`spaces.role.${role}`)),
          "beside",
        );
      }
      case "custom":
        return list(held as string[], "beside") || t("console.log.noRole");
      case "can":
        return (
          list(
            (held as Can[]).map((one) => t(`spaces.can.${one}`)),
            "beside",
          ) || t("spaces.roles.nothing")
        );
      case "joining":
        return t(`spaces.joining.is.${held as "open" | "by-link"}`);
      case "lists_games":
        return t(held === true ? "console.log.listsGames" : "console.log.listsNoGames");
      case "in_feed":
        return t(held === true ? "console.log.inFeed" : "console.log.notInFeed");
      case "on_discord":
        return t(held === true ? "console.log.onDiscord" : "console.log.notOnDiscord");
      case "roles_from":
        return held === null
          ? t("console.log.noRolesFrom")
          : t("console.log.rolesFrom", { server: held });
      case "late_hours":
        return t("console.log.lateHours", { hours: held });
      case "recaps":
        return t(`console.log.recaps.${held as Recaps}`);
      case "keeps": {
        const { chat, games } = held as KeepsFor;
        return list(
          [
            chat === null
              ? t("console.log.keepsChatUsual")
              : t("console.log.keepsChat", { count: chat }),
            games === null
              ? t("console.log.keepsGamesUsual")
              : t("console.log.keepsGames", { count: games }),
          ],
          "beside",
        );
      }
      case "locked":
        return t(held === true ? "console.log.locked" : "console.log.unlocked");
      case "outcome":
        return t(held === "overturned" ? "console.log.overturned" : "console.log.upheld");
      case "level":
        return t(`console.log.level.${held as "group" | "space" | "instance"}`);
      case "name":
        return String(held);
      // Only ids, which help nobody here.
      default:
        return null;
    }
  };
  return (value: unknown) => {
    // What was done comes before how long it lasts.
    const parts = recorded(value);
    const kind = parts.filter(([name]) => name === "kind");
    const said = [...kind, ...parts.filter(([name]) => name !== "kind")].map(say);
    const words = said.filter((one) => one !== null).map((one) => one.replace(/\.$/, ""));
    return words.join(". ") || null;
  };
}
