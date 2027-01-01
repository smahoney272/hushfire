import { Button } from "@hushfire/ui";
import { useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { useGamesNow } from "../game/useGamesNow";
import { gameTitle, offeredGames } from "../game/wording";
import { anything, chosen, whens, type Choices } from "./choices";
import { ComfortChoice, Field, LanguageOptions } from "./ListingFields";
import { lengths, useListingWords } from "./words";

const MOST_IN_WORDS = 100;

interface FindFormProps {
  /** What's shown now. */
  choices: Choices;
  onFind: (choices: Choices) => void;
}

/** Which games to see. Nothing changes until they ask, so a screen reader isn't told of every step. */
export function FindForm({ choices, onFind }: FindFormProps) {
  const { t, i18n } = useTranslation();
  const words = useListingWords();
  const { content } = useGamesNow();
  const { state } = useAccount();
  const grown = state.status === "signed-in" && state.account.age_band === "18+";
  const id = useId();
  const [draft, setDraft] = useState(choices);
  const set = (change: Partial<Choices>) => setDraft((was) => ({ ...was, ...change }));
  const [open] = useState(() =>
    chosen({ ...choices, words: "", free: false, when: null, game: null }),
  );
  const audiences = ["mixed", "adults-only"] as const;
  return (
    <form
      className="directory__find"
      aria-labelledby={`${id}-title`}
      onSubmit={(event) => {
        event.preventDefault();
        onFind({ ...draft, words: draft.words.trim() });
      }}
    >
      <h2 id={`${id}-title`} className="hf-heading">
        {t("directory.find.title")}
      </h2>
      <div className="directory__asks">
        <Field
          id={`${id}-words`}
          label={t("directory.find.words")}
          help={t("directory.find.wordsHelp")}
        >
          <input
            id={`${id}-words`}
            type="search"
            value={draft.words}
            maxLength={MOST_IN_WORDS}
            aria-describedby={`${id}-words-help`}
            onChange={(event) => set({ words: event.target.value })}
          />
        </Field>
        <Choose
          label={t("directory.find.when")}
          any={t("directory.find.anyTime")}
          options={whens}
          value={draft.when}
          say={(when) => t(`directory.find.${when}`)}
          onChoose={(when) => set({ when })}
        />
        <Choose
          label={t("directory.fact.game")}
          options={offeredGames(content.enabled_games)}
          value={draft.game}
          say={(game) => gameTitle(game, i18n.language)}
          onChoose={(game) => set({ game })}
        />
      </div>
      <label className="board__check">
        <input
          type="checkbox"
          checked={draft.free}
          onChange={(event) => set({ free: event.target.checked })}
        />
        {t("directory.find.free")}
      </label>
      <details className="board__more" open={open}>
        <summary>{t("directory.find.more")}</summary>
        <div className="directory__asks">
          {grown ? (
            <Choose
              label={t("directory.fact.played")}
              options={["online", "person"]}
              value={draft.in_person === null ? null : draft.in_person ? "person" : "online"}
              say={(where) => t(`directory.find.${where}`)}
              onChoose={(where) => set({ in_person: where === null ? null : where === "person" })}
            />
          ) : null}
          <Choose
            label={t("directory.fact.costs")}
            options={["free", "paid"]}
            value={draft.costs === null ? null : draft.costs ? "paid" : "free"}
            say={(which) => t(`directory.costs.${which}`)}
            onChoose={(which) => set({ costs: which === null ? null : which === "paid" })}
          />
          <Choose
            label={t("directory.find.longest")}
            options={lengths.map(String)}
            value={draft.minutes === null ? null : String(draft.minutes)}
            say={(minutes) => t("directory.find.atMost", { long: words.long(Number(minutes)) })}
            onChoose={(minutes) => set({ minutes: minutes === null ? null : Number(minutes) })}
          />
          <Choose
            label={t("directory.find.runBy")}
            options={["narrator", "rules"]}
            value={draft.narrated === null ? null : draft.narrated ? "narrator" : "rules"}
            say={(way) => t(`directory.find.${way}`)}
            onChoose={(way) => set({ narrated: way === null ? null : way === "narrator" })}
          />
          <Choose
            label={t("directory.fact.talking")}
            options={["voice", "text"]}
            value={draft.talking === "either" ? null : draft.talking}
            say={(way) => t(`directory.find.${way}`)}
            onChoose={(talking) => set({ talking })}
          />
          <Choose
            label={t("directory.find.experience")}
            options={["new", "played"]}
            value={draft.experience === "any" ? null : draft.experience}
            say={(one) => t(`directory.find.${one}`)}
            onChoose={(experience) => set({ experience })}
          />
          <Choose
            label={t("directory.fact.taking")}
            options={["instant", "request"]}
            value={draft.taking}
            say={(one) => t(`directory.taking.${one}`)}
            onChoose={(taking) => set({ taking })}
          />
          <Choose
            label={t("directory.fact.language")}
            value={draft.language}
            onChoose={(language) => set({ language })}
          >
            <LanguageOptions />
          </Choose>
          {grown ? (
            <Choose
              label={t("directory.fact.for")}
              options={audiences}
              value={draft.audience === "teens-only" ? null : draft.audience}
              say={(audience) => words.whom(audience)}
              onChoose={(audience) => set({ audience })}
            />
          ) : null}
        </div>
        <ComfortChoice
          help={t("directory.find.comfortHelp")}
          chosen={draft.comforts}
          onChange={(comforts) => set({ comforts })}
        />
      </details>
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("directory.find.go")}
        </Button>
        {chosen(draft) || chosen(choices) ? (
          <Button
            onClick={() => {
              setDraft(anything);
              onFind(anything);
            }}
          >
            {t("directory.find.clear")}
          </Button>
        ) : null}
      </div>
    </form>
  );
}

interface ChooseProps<T extends string> {
  label: string;
  /** What not choosing is called. */
  any?: string;
  options?: readonly T[];
  value: T | null;
  say?: (option: T) => string;
  onChoose: (option: T | null) => void;
  /** The options, if they aren't given. */
  children?: ReactNode;
}

/** One of several things, or any of them. */
function Choose<T extends string>(props: ChooseProps<T>) {
  const { label, any, options = [], value, say, onChoose, children } = props;
  const { t } = useTranslation();
  const id = useId();
  return (
    <Field id={id} label={label}>
      <select
        id={id}
        value={value ?? ""}
        onChange={(event) => onChoose((event.target.value || null) as T | null)}
      >
        <option value="">{any ?? t("directory.find.any")}</option>
        {options.map((option) => (
          <option key={option} value={option}>
            {say?.(option)}
          </option>
        ))}
        {children}
      </select>
    </Field>
  );
}
