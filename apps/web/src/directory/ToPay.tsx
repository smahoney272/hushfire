import { useTranslation } from "react-i18next";
import type { Cost } from "./generated/protocol";
import { HostLink } from "./HostLink";

interface ToPayProps {
  cost: Cost;
  /** Whether the address works as a link for whoever's looking. */
  opens: boolean;
  /** Whoever runs the game. */
  by: string;
}

/** What a game costs and where to pay, which is never here. */
export function ToPay({ cost, opens, by }: ToPayProps) {
  const { t } = useTranslation();
  return (
    <section aria-labelledby="listing-cost">
      <h2 id="listing-cost" className="hf-heading">
        {t("directory.costs.title", { price: cost.price })}
      </h2>
      <p>{t("directory.costs.where", { name: by })}</p>
      <p className="directory__link">
        <HostLink url={cost.page} opens={opens} />
      </p>
    </section>
  );
}
