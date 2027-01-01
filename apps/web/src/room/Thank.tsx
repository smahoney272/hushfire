import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Kudo, Reported, ThankRefused } from "./generated/protocol";
import type { Reportable } from "./ReportPanel";

/** What became of thanking someone. */
export type Thanking = "thanked" | ThankRefused;

interface ThankProps {
  /** Everyone else who took part in the game. */
  people: readonly Reportable[];
  offline: boolean;
  send: (about: Reported, kudos: Kudo[]) => Promise<Thanking>;
}

const forAnyone: readonly Kudo[] = ["welcoming", "good-teacher", "good-sport"];

const keyOf = (about: Reported) =>
  "person" in about ? `person-${about.person}` : `seat-${about.seat}`;

/**
 * Thanking people once a game is over (ADR 0128). They're only told how many people did, so nothing here is said to
 * anyone else.
 */
export function Thank({ people, offline, send }: ThankProps) {
  const { t } = useTranslation();
  const id = useId();
  const [whom, setWhom] = useState("");
  const [chosen, setChosen] = useState<Kudo[]>([]);
  const [problem, setProblem] = useState<ThankRefused | "nobody" | "nothing">();
  const [told, setTold] = useState<string>();
  const [busy, setBusy] = useState(false);
  const done = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (told) done.current?.focus();
  }, [told]);
  if (people.length === 0) return null;
  const person = people.find(({ about }) => keyOf(about) === whom);
  const kinds: readonly Kudo[] =
    person && "person" in person.about ? [...forAnyone, "great-narrator"] : forAnyone;
  const kudos = kinds.filter((kind) => chosen.includes(kind));

  const submit = async () => {
    if (busy || offline) return;
    setTold(undefined);
    if (!person || kudos.length === 0) {
      setProblem(person ? "nothing" : "nobody");
      return;
    }
    setProblem(undefined);
    setBusy(true);
    const outcome = await send(person.about, kudos);
    setBusy(false);
    if (outcome === "thanked") {
      setTold(person.name);
      setWhom("");
      setChosen([]);
    } else setProblem(outcome);
  };

  return (
    <section className="board__section room__keep" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("thank.title")}
      </h2>
      <p>{t("thank.lead")}</p>
      {told ? (
        <p ref={done} tabIndex={-1}>
          {t("thank.done", { name: told })}
        </p>
      ) : null}
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-whom`}>{t("thank.whom")}</label>
          <select
            id={`${id}-whom`}
            value={person ? whom : ""}
            aria-invalid={problem === "nobody"}
            aria-describedby={problem === "nobody" ? `${id}-problem` : undefined}
            onChange={(event) => {
              setWhom(event.target.value);
              setProblem(undefined);
            }}
          >
            <option value="">{t("thank.choose")}</option>
            {people.map(({ about, name }) => (
              <option key={keyOf(about)} value={keyOf(about)}>
                {name}
              </option>
            ))}
          </select>
        </div>
        <fieldset
          className="room__run-by"
          aria-describedby={problem === "nothing" ? `${id}-problem` : undefined}
        >
          <legend className="hf-label">{t("thank.for")}</legend>
          {kinds.map((kind) => (
            <label key={kind} className="board__check">
              <input
                type="checkbox"
                checked={chosen.includes(kind)}
                onChange={(event) => {
                  const on = event.target.checked;
                  setChosen((now) => (on ? [...now, kind] : now.filter((had) => had !== kind)));
                  setProblem(undefined);
                }}
              />
              <span>{t(`thank.kind.${kind}`)}</span>
            </label>
          ))}
        </fieldset>
        {problem ? (
          <p id={`${id}-problem`} role="alert" className="board__problem">
            {t(`thank.refused.${problem}`, { name: person?.name ?? "" })}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" disabled={busy || offline}>
            {t("thank.go")}
          </Button>
        </div>
      </form>
      <p className="hf-small board__muted">{t("thank.friends")}</p>
    </section>
  );
}
