import { Button } from "@hushfire/ui";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Choose, type Candidate } from "./Choose";
import type { Handing } from "./connection";
import { WHICH } from "./TwoNarrators";
import type { LobbyPerson, PersonId, Reported, WhichNarrator } from "./generated/protocol";

interface NarratorsProps {
  /** Who this device is. */
  you: PersonId;
  /** Everyone who runs the game, the lead first. */
  people: LobbyPerson[];
  /** Who last did something in the game, if it wasn't this person. */
  decided?: PersonId | undefined;
  /** Who can be asked to help: someone with no seat in a game being played. */
  helpers: LobbyPerson[];
  /** Who else could be given the lead, besides those already running the game. */
  others: Candidate[];
  /** Who is Narrator 1, then who is Narrator 2, in a game with two while two people run it. */
  two?: PersonId[] | undefined;
  onPlay: (person: PersonId, narrator: WhichNarrator) => Promise<Handing>;
  onHelp: (person: PersonId, helps: boolean) => Promise<Handing>;
  onHandOver: (to: Reported) => Promise<Handing>;
}

/** For those who run the game: who they are, who else helps, and handing over. */
export function Narrators(props: NarratorsProps) {
  const { you, people, decided, helpers, others, two = [], onPlay, onHelp, onHandOver } = props;
  const { t } = useTranslation();
  const heading = useRef<HTMLHeadingElement>(null);
  const [refused, setRefused] = useState<Exclude<Handing, "done">>();
  const id = useId();
  const [lead] = people;
  const leading = lead?.id === you;
  const settle = async (asked: Promise<Handing>) => {
    const outcome = await asked;
    setRefused(outcome === "done" ? undefined : outcome);
    // What was pressed may be gone.
    if (outcome === "done") heading.current?.focus();
  };
  const partners = people
    .filter((p) => p.id !== you)
    .map(({ id: person, name }) => ({ to: { person }, name }));
  const played = (person: PersonId) => WHICH[two.indexOf(person)];
  const last = people.find((p) => p.id === decided);
  return (
    <section aria-labelledby={id} className="board__section room__keep">
      <h2 id={id} ref={heading} className="hf-heading" tabIndex={-1}>
        {t("room.narrators.title")}
      </h2>
      <ul className="room__people">
        {people.map((person) => (
          <li key={person.id}>
            <span>
              {person.name}
              {person.id === you ? <strong> · {t("status.you")}</strong> : null}
              <span className="board__muted">
                {" · "}
                {t(person === lead ? "room.narrators.leads" : "room.narrators.helps")}
                {WHICH.filter((which) => which === played(person.id)).map(
                  (which) => ` · ${t(`room.narrators.two.${which}`)}`,
                )}
                {person.connected ? null : ` · ${t("board.players.away")}`}
              </span>
            </span>
            {leading && two.length > 0
              ? WHICH.filter((which) => which !== played(person.id)).map((which) => (
                  <Button key={which} onClick={() => void settle(onPlay(person.id, which))}>
                    {t(`room.narrators.two.be.${which}`, { name: person.name })}
                  </Button>
                ))
              : null}
            {person !== lead && (leading || person.id === you) ? (
              <Button onClick={() => void settle(onHelp(person.id, false))}>
                {person.id === you
                  ? t("room.narrators.stop")
                  : t("room.narrators.remove", { name: person.name })}
              </Button>
            ) : null}
          </li>
        ))}
      </ul>
      {two.length > 0 ? <p className="hf-small">{t("room.narrators.two.help")}</p> : null}
      {last && last.id !== you ? (
        <p className="hf-small">{t("room.narrators.decided", { name: last.name })}</p>
      ) : null}
      {refused ? (
        <p role="alert" className="board__problem">
          {t(`room.narrators.refused.${refused}`)}
        </p>
      ) : null}
      {leading ? (
        <>
          <Choose
            label={t("room.narrators.help")}
            help={t("room.narrators.helpHelp")}
            go={(name) => t("room.narrators.add", { name })}
            from={helpers.map(({ id: person, name }) => ({ to: { person }, name }))}
            onChoose={(to) => {
              if ("person" in to) void settle(onHelp(to.person, true));
            }}
          />
          <Choose
            label={t("room.narrators.handOver")}
            help={t("room.narrators.handOverHelp")}
            go={(name) => t("room.narrators.handTo", { name })}
            from={[...partners, ...others]}
            onChoose={(to) => void settle(onHandOver(to))}
          />
        </>
      ) : lead && !lead.connected ? (
        <div className="board__fix">
          <p className="hf-small">{t("room.narrators.takeOverHelp", { name: lead.name })}</p>
          <Button variant="primary" onClick={() => void settle(onHandOver({ person: you }))}>
            {t("room.narrators.takeOver")}
          </Button>
        </div>
      ) : (
        <p className="hf-small board__muted">{t("room.narrators.leadOnly")}</p>
      )}
    </section>
  );
}
