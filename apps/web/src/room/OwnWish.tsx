import type { Wish } from "@hushfire/engine/board";
import { useTranslation } from "react-i18next";
import { WishFields } from "../game/WishFields";

interface OwnWishProps {
  game: string;
  wish: Wish;
  /** Whether the rules run the game, so there's no Narrator to tell. */
  rules: boolean;
  onChange: (wish: Wish) => void;
}

/** What a player would rather be dealt, which they choose for themself. Nobody else sees it here. */
export function OwnWish({ game, wish, rules, onChange }: OwnWishProps) {
  const { t } = useTranslation();
  return (
    <details className="board__more">
      <summary>{t("room.wish.title")}</summary>
      <p className="hf-small board__muted">{t("room.wish.help")}</p>
      <p className="hf-small board__muted">{t(rules ? "room.wish.whoRules" : "room.wish.who")}</p>
      <WishFields game={game} legend={t("room.wish.legend")} wish={wish} onChange={onChange} />
    </details>
  );
}
