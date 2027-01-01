import type { Wish } from "@hushfire/engine/board";
import { factsOf } from "../game/library";
import { useTranslation } from "react-i18next";
import { WishFields } from "../game/WishFields";

/** What each player would rather be dealt, by name. */
export type Wishes = Readonly<Record<string, Wish>>;

/** What this game can take into account: the wishes about a team or a kind of role that it has. */
export function wishesFor(game: string, names: readonly string[], wishes: Wishes) {
  const played = factsOf(game);
  const bySeat: Record<number, Wish> = {};
  names.forEach((name, seat) => {
    const wish = wishes[name];
    const simple = wish?.simple === true && played?.complex === true;
    const avoids = (wish?.avoids ?? []).filter((team) => played?.teams.includes(team));
    if (simple || avoids.length > 0) bySeat[seat] = { simple, avoids };
  });
  return bySeat;
}

interface WishChoiceProps {
  game: string;
  names: readonly string[];
  wishes: Wishes;
  onChange: (wishes: Wishes) => void;
}

/** What players have told the Narrator they'd rather be dealt. Closed until someone has asked. */
export function WishChoice({ game, names, wishes, onChange }: WishChoiceProps) {
  const { t } = useTranslation();
  const people = [...new Set(names)];
  if (people.length === 0) return null;
  return (
    <details className="board__more">
      <summary>{t("inPerson.wishes.title")}</summary>
      <p className="hf-small board__muted">{t("inPerson.wishes.help")}</p>
      {people.map((name) => (
        <WishFields
          key={name}
          game={game}
          legend={name}
          wish={wishes[name] ?? {}}
          onChange={(wish) => onChange({ ...wishes, [name]: wish })}
        />
      ))}
    </details>
  );
}
