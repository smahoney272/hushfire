import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Cameras, PersonId, VoicePerson } from "../generated/protocol";
import type { Levels } from "./choices";
import { Film } from "./Film";
import type { Picture } from "./line";
import type { OwnCamera } from "./useCamera";

interface CamerasPartProps {
  cameras: Cameras;
  /** Whether everyone may have theirs on, not only those who sign. */
  forAll: boolean;
  people: readonly VoicePerson[];
  /** Who this person is, once the room has said. */
  you: PersonId | undefined;
  own: OwnCamera;
  pictures: readonly Picture[];
  talking: readonly PersonId[];
  levels: Levels;
  onLevels: (levels: Levels) => void;
  /** Whether they're shown in people's seats as well. */
  inSeats: boolean;
  onSeats: (shown: boolean) => void;
  /** Whether what's behind this person is blurred. */
  blurred: boolean;
  onBlur: (blurred: boolean) => void;
}

/** The cameras in a room's voice, and turning this person's own on (ADR 0157). */
export function CamerasPart(props: CamerasPartProps) {
  const { cameras, forAll, people, you, own, pictures, talking, levels, onLevels } = props;
  const { inSeats, onSeats, blurred, onBlur } = props;
  const { t } = useTranslation();
  const id = useId();
  const [pinned, setPinned] = useState<PersonId>();
  // Who signs is large for everyone from the start, and each person can change that for themselves.
  const [small, setSmall] = useState<readonly PersonId[]>([]);
  const { on, signs = [], asleep = false } = cameras;
  const isLarge = (person: PersonId) =>
    pinned === person || (signs.includes(person) && !small.includes(person));
  const setLarge = (person: PersonId, large: boolean) => {
    setPinned((now) => (large ? person : now === person ? undefined : now));
    setSmall((now) => [...now.filter((other) => other !== person), ...(large ? [] : [person])]);
  };
  const shown = people.filter((person) => on.includes(person.id));
  const first = shown.filter((person) => signs.includes(person.id));
  const inOrder = [...first, ...shown.filter((person) => !signs.includes(person.id))];
  const mine = you !== undefined && on.includes(you);
  const hide = (person: PersonId, hidden: boolean) => {
    const others = levels.hidden.filter((other) => other !== person);
    onLevels({ ...levels, hidden: hidden ? [...others, person] : others });
  };
  return (
    <section className="voice__cameras" aria-labelledby={`${id}-title`}>
      <h3 id={`${id}-title`} className="hf-subheading">
        {t("voice.cameras.title")}
      </h3>
      <p id={`${id}-help`}>{t("voice.cameras.help")}</p>
      <div role="status">{asleep ? <p>{t("voice.cameras.asleep")}</p> : null}</div>
      {on.length > 0 ? (
        <ul className="voice__tiles" aria-label={t("voice.cameras.on")}>
          {inOrder.map(({ id: person, name }) => (
            <Tile
              key={person}
              name={person === you ? t("voice.you", { name }) : name}
              asleep={asleep}
              signs={signs.includes(person)}
              talking={talking.includes(person)}
              large={isLarge(person)}
              hidden={levels.hidden.includes(person)}
              own={person === you ? own.picture : undefined}
              picture={pictures.find((picture) => picture.person === person)}
              onLarge={(large) => setLarge(person, large)}
              onHide={person === you ? undefined : (hidden) => hide(person, hidden)}
            />
          ))}
        </ul>
      ) : (
        <p>{t("voice.cameras.nobody")}</p>
      )}
      <label className="board__check">
        <input
          type="checkbox"
          checked={inSeats}
          onChange={(event) => onSeats(event.target.checked)}
        />
        {t("voice.cameras.inSeats")}
      </label>
      <label className="board__check">
        <input
          type="checkbox"
          checked={blurred}
          aria-describedby={`${id}-blur`}
          onChange={(event) => onBlur(event.target.checked)}
        />
        {t("voice.cameras.blur")}
      </label>
      <p id={`${id}-blur`} className="hf-small board__muted">
        {t("voice.cameras.blurHelp")}
      </p>
      {forAll || (you !== undefined && signs.includes(you)) ? (
        <div className="board__buttons">
          <Button onClick={() => own.turn(!mine)} aria-describedby={`${id}-help`}>
            {t(mine ? "voice.cameras.turnOff" : "voice.cameras.turnOn")}
          </Button>
        </div>
      ) : null}
      {own.failed ? (
        <p role="alert" className="board__problem">
          {t(`voice.cameras.failed.${own.failed}`)}
        </p>
      ) : null}
    </section>
  );
}

interface TileProps {
  name: string;
  asleep: boolean;
  signs: boolean;
  talking: boolean;
  large: boolean;
  hidden: boolean;
  /** What this person's own camera sees, if it's theirs. */
  own: MediaStream | undefined;
  picture: Picture | undefined;
  onLarge: (large: boolean) => void;
  /** Hides it on this device, unless it's their own. */
  onHide: ((hidden: boolean) => void) | undefined;
}

function Tile(props: TileProps) {
  const { name, asleep, signs, talking, large, hidden, own, picture, onLarge, onHide } = props;
  const { t } = useTranslation();
  const shown = !asleep && !hidden && (picture !== undefined || own !== undefined);
  return (
    <li className={large ? "voice__tile voice__tile--large" : "voice__tile"}>
      <div className={talking ? "voice__picture voice__picture--talking" : "voice__picture"}>
        {shown ? (
          <Film own={own} picture={picture} />
        ) : (
          <span>
            {t(
              hidden
                ? "voice.cameras.hidden"
                : asleep
                  ? "voice.cameras.sleeping"
                  : "voice.cameras.none",
            )}
          </span>
        )}
      </div>
      <span>
        {name}
        {signs ? <strong> · {t("voice.cameras.signs")}</strong> : null}
        {talking ? <strong className="voice__talking"> · {t("voice.talking")}</strong> : null}
      </span>
      <div className="voice__person">
        {shown ? (
          <Button
            onClick={() => onLarge(!large)}
            aria-label={t(large ? "voice.cameras.smallerOne" : "voice.cameras.largerOne", { name })}
          >
            {t(large ? "voice.cameras.smaller" : "voice.cameras.larger")}
          </Button>
        ) : null}
        {onHide ? (
          <Button
            onClick={() => onHide(!hidden)}
            aria-label={t(hidden ? "voice.cameras.showOne" : "voice.cameras.hideOne", { name })}
          >
            {t(hidden ? "voice.cameras.show" : "voice.cameras.hide")}
          </Button>
        ) : null}
      </div>
    </li>
  );
}
