import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { usePacks, wordsOf } from "../game/library";
import { gameTitle, titleIn } from "../game/wording";
import { AddPack } from "./AddPack";
import type { Answer, Packs } from "./api";
import type { PackAbout } from "./generated/protocol";
import { PackFacts } from "./PackFacts";
import "../board/board.css";
import "../console/console.css";

interface PackManagerProps<Reason, Pack extends PackAbout> {
  /** Where they are. It has to stay the same one while the screen is open. */
  packs: Packs<Reason, Pack>;
  /** Whether that's one space, and not the whole instance. */
  inSpace: boolean;
  /** Says why the server wouldn't. */
  explain: (reason: Reason) => string;
  /** Why there's nothing to show, and what to do about it. */
  problem: (reason: Reason, retry: () => void) => ReactNode;
  /** More to say or do about each, which can have them looked up again, and says something if it's gone. */
  more?: (pack: Pack, name: string, again: (gone: string) => Promise<void>) => ReactNode;
  /** An operator has been asked for a pack. */
  onAsked?: () => void;
}

/** Lists the packs somewhere has besides those that come with the app, and adds and removes them. */
export function PackManager<Reason extends string, Pack extends PackAbout>({
  packs: at,
  inSpace,
  explain,
  problem: showProblem,
  more,
  onAsked,
}: PackManagerProps<Reason, Pack>) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [packs, setPacks] = useState<Pack[]>();
  const [unseen, setUnseen] = useState<Reason>();
  const [removing, setRemoving] = useState<string>();
  const [problem, setProblem] = useState<Reason>();
  const [done, setDone] = useState("");
  // How many packs have gone since they asked for more about one.
  const [left, setLeft] = useState(0);
  const busy = useRef(false);
  const list = useRef<HTMLHeadingElement>(null);
  usePacks((packs ?? []).map(({ fingerprint }) => fingerprint));

  const take = useCallback((answer: Answer<Pack[], Reason>) => {
    if (answer.ok) setPacks(answer.value);
    setUnseen(answer.ok ? undefined : answer.reason);
  }, []);
  useEffect(() => {
    let live = true;
    void at.installed().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [at, take]);
  useEffect(() => {
    // What they pressed went with it.
    if (left > 0) list.current?.focus();
  }, [left]);

  const nameOf = ({ id: pack, games }: PackAbout) => {
    const words = wordsOf(games[0] ?? "")?.words.text;
    return (words && titleIn(words, "pack-name", i18n.language)) ?? pack;
  };
  const remove = async (pack: PackAbout) => {
    if (busy.current) return;
    busy.current = true;
    setProblem(undefined);
    const answer = await at.remove(pack.id);
    if (answer.ok) {
      const said = t("packs.removed", { name: nameOf(pack) });
      take(await at.installed());
      setRemoving(undefined);
      setDone(said);
      // The button they pressed is gone.
      list.current?.focus();
    } else setProblem(answer.reason);
    busy.current = false;
  };

  const again = async (pack: Pack, gone: string) => {
    const answer = await at.installed();
    take(answer);
    if (answer.ok && !answer.value.some(({ id }) => id === pack.id)) {
      setDone(gone);
      setLeft((times) => times + 1);
    }
  };

  return (
    <>
      {unseen === undefined
        ? null
        : showProblem(unseen, () => {
            setUnseen(undefined);
            void at.installed().then(take);
          })}
      {!packs && !unseen ? <p role="status">{t("console.loading")}</p> : null}
      {packs && !unseen ? (
        <>
          <section aria-labelledby={`${id}-installed`} className="console__part">
            <h2 id={`${id}-installed`} ref={list} tabIndex={-1} className="hf-heading">
              {t("packs.installed")}
            </h2>
            <p role="status">{done}</p>
            {packs.length === 0 ? <p>{t(inSpace ? "packs.none_place" : "packs.none")}</p> : null}
            <ul className="console__list">
              {packs.map((pack) => {
                const name = nameOf(pack);
                return (
                  <li key={pack.id} className="packs__one">
                    <h3 className="hf-subheading">{name}</h3>
                    <PackFacts
                      pack={pack}
                      games={pack.games.map((game) => gameTitle(game, i18n.language))}
                    />
                    {more?.(pack, name, (gone) => again(pack, gone))}
                    {removing === pack.id ? <p>{t("packs.removeMeans")}</p> : null}
                    {problem && removing === pack.id ? (
                      <p role="alert" className="board__problem">
                        {explain(problem)}
                      </p>
                    ) : null}
                    <div className="board__buttons">
                      <Button
                        onClick={() => {
                          setDone("");
                          if (removing === pack.id) void remove(pack);
                          else setRemoving(pack.id);
                        }}
                      >
                        {t(removing === pack.id ? "packs.sure" : "packs.remove", {
                          name,
                        })}
                      </Button>
                      {removing === pack.id ? (
                        <Button
                          onClick={() => {
                            setRemoving(undefined);
                            setProblem(undefined);
                          }}
                        >
                          {t("packs.keep")}
                        </Button>
                      ) : null}
                    </div>
                  </li>
                );
              })}
            </ul>
          </section>
          <AddPack
            packs={at}
            inSpace={inSpace}
            explain={explain}
            onInstalled={(name, waits) => {
              const done = inSpace ? "packs.done_place" : "packs.done";
              setDone(t(waits ? "packs.wanted.done" : done, { name }));
              if (waits) onAsked?.();
              void at.installed().then(take);
              list.current?.focus();
            }}
          />
        </>
      ) : null}
    </>
  );
}
