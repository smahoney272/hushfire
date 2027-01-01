import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import { useAddedPacks, useKeptPacks } from "../game/onDevice";
import { loadOnDevice, type LoadEngine } from "../shared/loadEngine";
import { usePageTitle } from "../shared/usePageTitle";
import { GameScreen } from "./GameScreen";
import { MovedGame } from "./moving/MovedGame";
import { useArriving } from "./moving/link";
import { RestoreForm } from "./phones/RestoreForm";
import { StartForm } from "./StartForm";
import type { SavedGame } from "./storage";
import { useInPersonGame } from "./useInPersonGame";
import "../board/board.css";

/**
 * The Narrator's board for a game at a real table. This device runs the whole game, with no
 * connection needed.
 */
export function InPersonScreen({ load = loadOnDevice }: { load?: LoadEngine }) {
  const { t } = useTranslation();
  usePageTitle(t("inPerson.title"));
  const now = useKeptPacks();
  const { stage, start, act, join, leave, answerFor, setPhones, restore, giveUp } =
    useInPersonGame(load);
  const [arriving, arrived] = useArriving();
  const carryOn = (game: SavedGame) => {
    const opened = restore(game);
    if (opened) arrived();
    return opened;
  };
  const engine = stage.at === "starting" ? stage.engine : undefined;
  const { missing } = useAddedPacks(engine, now.content.packs ?? []);

  if (stage.at === "playing")
    return (
      <GameScreen
        engine={stage.engine}
        game={stage.game}
        act={act}
        join={join}
        leave={leave}
        answerFor={answerFor}
        setPhones={setPhones}
        giveUp={giveUp}
        arriving={arriving !== undefined}
      />
    );
  if (stage.at === "moved")
    return <MovedGame game={stage.game} onRestore={carryOn} onDelete={leave} />;
  return (
    <div className="board">
      <h1 className="hf-title">{t("inPerson.title")}</h1>
      {stage.at === "loading" ? <p role="status">{t("inPerson.loading")}</p> : null}
      {stage.at === "failed" ? <p role="alert">{t("inPerson.failed")}</p> : null}
      {stage.at === "unreadable" ? (
        <>
          <p role="alert">{t("inPerson.unreadable")}</p>
          <div className="board__buttons">
            <Button onClick={leave}>{t("inPerson.deleteIt")}</Button>
          </div>
        </>
      ) : null}
      {stage.at === "starting" ? (
        <StartForm
          games={stage.engine.games(now.content.enabled_games)}
          names={stage.names}
          before={stage.before}
          onStart={start}
          load={load}
        />
      ) : null}
      {stage.at === "starting" && missing ? <p role="status">{t("inPerson.missing")}</p> : null}
      {stage.at === "starting" ? (
        <RestoreForm key={arriving?.code} arriving={arriving} onRestore={carryOn} />
      ) : null}
    </div>
  );
}
