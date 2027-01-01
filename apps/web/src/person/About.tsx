import { Picture } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import { useListingWords } from "../directory/words";
import { useGameNames } from "../history/useGameNames";
import { photoOf } from "../shared/photoOf";
import type { PersonView } from "../spaces/generated/protocol";

interface AboutProps {
  person: PersonView;
  /** The level its headings start at. */
  level: 2 | 3;
}

/** What someone's page says of them. It's the same for whoever looks and in their own preview (ADR 0151). */
export function About({ person, level }: AboutProps) {
  const { t } = useTranslation();
  const { thanked } = useListingWords();
  const { title } = useGameNames(person.games);
  const { name, pronouns, picture, photo, describes, games, kudos, reliable } = person;
  const Heading = `h${level}` as const;
  const says = [
    ...(describes ? [t(`person.describes.${describes}`)] : []),
    ...(kudos.length > 0 ? [t("person.thanked", { kinds: thanked(kudos) })] : []),
  ];
  return (
    <>
      <div className="spaces__who">
        <Picture name={name} picture={picture ?? undefined} photo={photoOf(photo)} size={64} />
        {pronouns ? <span>{pronouns}</span> : null}
      </div>
      {says.map((line) => (
        <p key={line}>{line}</p>
      ))}
      {reliable ? (
        <section className="spaces__part">
          <Heading className="hf-heading">{t("person.record.title")}</Heading>
          <ul>
            {reliable.gave_up + reliable.absent === 0 ? <li>{t("person.record.good")}</li> : null}
            {reliable.gave_up > 0 ? (
              <li>{t("directory.record.gaveUp", { count: reliable.gave_up })}</li>
            ) : null}
            {reliable.absent > 0 ? (
              <li>{t("directory.record.absent", { count: reliable.absent })}</li>
            ) : null}
          </ul>
        </section>
      ) : null}
      {games.length > 0 ? (
        <section className="spaces__part">
          <Heading className="hf-heading">{t("person.games")}</Heading>
          <ul>
            {games.map(({ game }) => (
              <li key={game}>{title(game)}</li>
            ))}
          </ul>
        </section>
      ) : null}
      {says.length + games.length === 0 && !reliable ? <p>{t("person.nothing")}</p> : null}
    </>
  );
}
