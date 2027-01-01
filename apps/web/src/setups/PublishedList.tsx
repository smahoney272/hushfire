import { Button } from "@hushfire/ui";
import { useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { gameTitle } from "../game/wording";
import { anything, asks, found, orders, ratings, type Finding, type Order } from "./finding";
import type { PublishedSetup } from "./generated/protocol";
import { SetupAbout } from "./SetupAbout";
import "./setups.css";

/** How many are shown at first, and with each press for more. */
const PAGE = 10;

interface PublishedListProps {
  all: readonly PublishedSetup[];
  /** What can be done with one, given what it's called. */
  children: (one: PublishedSetup, name: string) => ReactNode;
}

/** What one is called: a game that comes as it is goes by its own name. */
export const nameOf = ({ setup }: PublishedSetup, language: string) =>
  setup.name || gameTitle(setup.game, language);

/** Setups anyone here can start from, and finding one (ADR 0142). It can be inside a form, so isn't one itself. */
export function PublishedList({ all, children }: PublishedListProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [finding, setFinding] = useState(anything);
  const [most, setMost] = useState(PAGE);
  const first = useRef<HTMLLIElement>(null);
  const language = i18n.language;
  const called = (one: PublishedSetup) => nameOf(one, language);
  const games = [...new Set(all.map(({ setup }) => setup.game))];
  const fit = found(all, finding, called, language);
  const look = (change: Partial<Finding>) => {
    setFinding({ ...finding, ...change });
    setMost(PAGE);
  };
  return (
    <div className="setup__fields">
      <div
        className="setups__find"
        role="search"
        aria-label={t("setups.published.find")}
        onKeyDown={(event) => {
          // Or it would send the form this is in.
          if (event.key === "Enter" && event.target instanceof HTMLInputElement)
            event.preventDefault();
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-words`}>{t("setups.published.words")}</label>
          <input
            id={`${id}-words`}
            type="search"
            autoComplete="off"
            value={finding.words}
            onChange={(event) => look({ words: event.target.value })}
          />
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-players`}>{t("setups.published.players")}</label>
          <input
            id={`${id}-players`}
            type="number"
            inputMode="numeric"
            min={1}
            value={finding.players}
            onChange={(event) => look({ players: event.target.value })}
          />
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-suits`}>{t("setups.published.suits")}</label>
          <select
            id={`${id}-suits`}
            value={finding.suits}
            onChange={(event) => look({ suits: event.target.value as Finding["suits"] })}
          >
            <option value="">{t("setups.published.anyAge")}</option>
            {ratings.map((rating) => (
              <option key={rating} value={rating}>
                {t(`game.rating.${rating}`)}
              </option>
            ))}
          </select>
        </div>
        {games.length > 1 ? (
          <div className="board__field">
            <label htmlFor={`${id}-game`}>{t("setups.published.game")}</label>
            <select
              id={`${id}-game`}
              value={finding.game}
              onChange={(event) => look({ game: event.target.value })}
            >
              <option value="">{t("setups.published.anyGame")}</option>
              {games.map((game) => (
                <option key={game} value={game}>
                  {gameTitle(game, language)}
                </option>
              ))}
            </select>
          </div>
        ) : null}
        <div className="board__field">
          <label htmlFor={`${id}-order`}>{t("setups.published.order.label")}</label>
          <select
            id={`${id}-order`}
            value={finding.order}
            onChange={(event) => look({ order: event.target.value as Order })}
          >
            {orders.map((order) => (
              <option key={order} value={order}>
                {t(`setups.published.order.${order}`)}
              </option>
            ))}
          </select>
        </div>
      </div>
      <p role="status">{t("setups.published.count", { count: fit.length })}</p>
      <ul className="setups__list">
        {fit.slice(0, most).map((one, at) => {
          const name = called(one);
          const { players, roles, complex: count } = one;
          return (
            <li
              key={one.id ?? one.setup.game}
              ref={at === most - PAGE ? first : undefined}
              tabIndex={-1}
            >
              <strong>{name}</strong>
              <p className="hf-small">
                {one.id === null
                  ? t("setups.published.asItComes")
                  : gameTitle(one.setup.game, language)}
                {players ? ` · ${t("setups.published.for", { ...players })}` : null}
              </p>
              <p className="hf-small">
                {t(`setups.published.asks.${asks(one)}`, { count, roles })}
              </p>
              {one.plays > 0 ? (
                <p className="hf-small">
                  {t("setups.published.plays", { count: one.plays })}
                  {one.likes > 0 ? ` ${t("setups.published.likes", { count: one.likes })}` : null}
                </p>
              ) : null}
              <SetupAbout setup={one.setup} />
              {one.hidden ? <p>{t("setups.published.hidden")}</p> : null}
              {players === null ? <p>{t("setups.published.changed")}</p> : null}
              {children(one, name)}
            </li>
          );
        })}
      </ul>
      {fit.length > most ? (
        <div className="board__buttons">
          <Button
            onClick={() => {
              setMost(most + PAGE);
              // The button may be gone, so they go on from the first new one.
              requestAnimationFrame(() => first.current?.focus());
            }}
          >
            {t("setups.published.more")}
          </Button>
        </div>
      ) : null}
    </div>
  );
}
