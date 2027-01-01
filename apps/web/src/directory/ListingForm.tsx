import { Button } from "@hushfire/ui";
import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { factsOf, suits } from "../game/library";
import { useGamesNow } from "../game/useGamesNow";
import { gameTitle, offeredGames } from "../game/wording";
import { GameChoice } from "../game/GameChoice";
import { usePageTitle } from "../shared/usePageTitle";
import type { Audience } from "../safety/generated/protocol";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { isAboutName, MOST_IN_A_SPACE_NAME, NameField } from "../spaces/NameField";
import { changeListing, makeListing, type ListingPlace } from "./api";
import type { Experience, ListingView, Saying, Taking, Talking } from "./generated/protocol";
import { ComfortChoice, Field, LanguageOptions, Pick } from "./ListingFields";
import { KeepTemplate, StartFrom, useTemplates } from "./Templates";
import { comfortsFor, lengths, useListingWords } from "./words";
import "../board/board.css";
import "../spaces/spaces.css";
import "./directory.css";

const MOST_IN_ABOUT = 500;
const MOST_IN_AREA = 60;
const MOST_IN_ADDRESS = 200;
const MOST_IN_PRICE = 30;
const MOST_IN_PAGE = 200;
const MOST_SEATS = 50;
const MOST_STANDBY = 5;
const DAYS_AHEAD = 90;
const talkings: readonly Talking[] = ["voice", "text", "either"];
const experiences: readonly Experience[] = ["any", "new", "played"];
const takings: readonly Taking[] = ["instant", "members", "request", "invited"];
/** How many weeks apart a game can be. */
const apart = [1, 2, 3, 4];
const MOST_QUESTIONS = 3;
const MOST_IN_QUESTION = 100;
/** Where a new listing's game is, and what can be played there. */
export interface PlaceToListIn {
  at: ListingPlace;
  name: string;
  audience: Audience | null;
  games: string[];
  /** Whether its listed games are in the instance's public feed. */
  inFeed: boolean;
  /** Whether they're posted on Discord. */
  onDiscord: boolean;
}

type ListingFormProps = { place: PlaceToListIn } | { listing: ListingView };

/** A time as a date and time field has it, in this device's time zone. */
function asField(seconds: number): string {
  const at = new Date(seconds * 1000);
  return new Date(at.getTime() - at.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

/** Lists a game, or changes what a listing says. */
export function ListingForm(props: ListingFormProps) {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();
  const words = useListingWords();
  const id = useId();
  const listing = "listing" in props ? props.listing : undefined;
  const place = "place" in props ? props.place : undefined;
  const title = t(listing ? "directory.form.change" : "directory.form.title");
  usePageTitle(title);

  const { content } = useGamesNow();
  const audience = listing?.audience ?? place?.audience ?? "mixed";
  // A game only its own space has stays on offer to whoever listed it.
  const own = listing ? [listing.says.game] : (place?.games ?? []);
  const games = offeredGames([...content.enabled_games, ...own]).filter((g) => suits(g, audience));
  const [says, setSays] = useState<Saying>(
    () =>
      listing?.says ?? {
        title: "",
        about: "",
        game: games[0] ?? "",
        minutes: 90,
        seats: 10,
        narrated: true,
        talking: "voice",
        experience: "any",
        taking: "instant",
        language: i18n.language.split("-")[0] ?? "en",
        comforts: [],
        questions: [],
        standby: 0,
        late: false,
        lets_go: false,
      },
  );
  const set = (change: Partial<Saying>) => setSays((was) => ({ ...was, ...change }));
  // One left blank stays where it is while they write, and the server leaves it out.
  const questions = Array.from({ length: MOST_QUESTIONS }, (_, at) => says.questions[at] ?? "");
  const [meets, setMeets] = useState(says.area !== undefined);
  const [streams, setStreams] = useState(says.stream !== undefined);
  const [costs, setCosts] = useState(says.cost !== undefined);
  const [address, setAddress] = useState(listing?.address ?? "");
  const [startsAt, setStartsAt] = useState(() => (listing ? asField(listing.starts_at) : ""));
  const [[earliest, latest]] = useState(() => {
    const now = Date.now() / 1000;
    return [asField(now), asField(now + DAYS_AHEAD * 24 * 60 * 60)];
  });
  const [problem, setProblem] = useState<SpaceRefused>();
  const [weeks, setWeeks] = useState(0);
  const [template, setTemplate] = useState<string>();
  const [later, setLater] = useState(false);
  const sending = useRef(false);
  const kept = useTemplates(place?.at);
  const alert = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (problem) alert.current?.focus();
  }, [problem]);

  const narrator = factsOf(says.game)?.narrator ?? "optional";
  const narrated = narrator === "needed" || (narrator === "optional" && says.narrated);
  const offers = comfortsFor(meets);
  const { area = "", cost = { price: "", page: "" }, stream = "", ...rest } = says;
  const said: Saying = {
    ...rest,
    ...(meets ? { area } : {}),
    ...(costs ? { cost } : {}),
    ...(streams ? { stream } : {}),
    narrated,
    comforts: says.comforts.filter((comfort) => offers.includes(comfort)),
  };
  const send = async () => {
    if (sending.current) return;
    sending.current = true;
    setProblem(undefined);
    const body = {
      starts_at: Math.floor(new Date(startsAt).getTime() / 1000),
      says: said,
      ...(meets && address.trim() ? { address } : {}),
      ...(place && weeks > 0
        ? { repeats: { weeks, zone: Intl.DateTimeFormat().resolvedOptions().timeZone } }
        : {}),
      ...(listing?.weeks ? { later } : {}),
      ...(template === undefined ? {} : { template }),
    };
    const answer = place
      ? await makeListing(place.at, body)
      : await changeListing(listing?.id ?? "", body);
    sending.current = false;
    if (!answer.ok) setProblem(answer.reason);
    else {
      const made = answer.value?.id ?? listing?.id ?? "";
      await navigate({ to: "/games/$listing", params: { listing: made } });
    }
  };

  const wrong = problem && isAboutName(problem) ? `${id}-problem` : undefined;
  return (
    <div className="board">
      <h1 className="hf-title">{title}</h1>
      {place ? <p>{t("directory.form.lead", { place: place.name })}</p> : null}
      {place?.inFeed ? <p>{t("directory.form.inFeed")}</p> : null}
      {place?.onDiscord ? <p>{t("directory.form.onDiscord")}</p> : null}
      {problem ? (
        <p ref={alert} id={`${id}-problem`} role="alert" tabIndex={-1} className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      {place ? (
        <StartFrom
          templates={kept.templates}
          games={games}
          onUse={(template) => {
            setSays(template.says);
            // Only adults can be asked to meet in person.
            setMeets(template.says.area !== undefined && audience === "adults-only");
            setCosts(template.says.cost !== undefined);
            setStreams(template.says.stream !== undefined);
            setWeeks(template.weeks ?? 0);
            setTemplate(template.id);
          }}
          onRemove={kept.load}
        />
      ) : null}
      <form
        className="board__start directory__form"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <NameField
          label={t("directory.form.name")}
          help={t("directory.form.nameHelp", { count: MOST_IN_A_SPACE_NAME })}
          value={says.title}
          most={MOST_IN_A_SPACE_NAME}
          problem={wrong}
          onChange={(value) => set({ title: value })}
        />
        <Field
          id={`${id}-about`}
          label={t("directory.form.about")}
          help={t("directory.form.aboutHelp", { count: MOST_IN_ABOUT })}
        >
          <textarea
            id={`${id}-about`}
            rows={4}
            value={says.about}
            maxLength={MOST_IN_ABOUT}
            aria-describedby={`${id}-about-help`}
            onChange={(event) => set({ about: event.target.value })}
          />
        </Field>
        {games.length === 1 ? (
          <p>{t("directory.form.only", { game: gameTitle(says.game, i18n.language) })}</p>
        ) : null}
        <GameChoice games={games} game={says.game} onChange={(game) => set({ game })} />
        {narrator === "optional" ? (
          <Pick
            legend={t("directory.form.runBy")}
            options={["narrator", "rules"]}
            chosen={says.narrated ? "narrator" : "rules"}
            say={(way) => t(`room.runBy.${way}`)}
            onChoose={(way) => set({ narrated: way === "narrator" })}
          />
        ) : null}
        <Field
          id={`${id}-starts`}
          label={t("directory.fact.starts")}
          help={t("directory.form.startsHelp", { zone: words.zone(), count: DAYS_AHEAD })}
        >
          <input
            id={`${id}-starts`}
            type="datetime-local"
            required
            value={startsAt}
            min={earliest}
            max={latest}
            aria-describedby={`${id}-starts-help`}
            onChange={(event) => setStartsAt(event.target.value)}
          />
        </Field>
        {place ? (
          <Field
            id={`${id}-repeats`}
            label={t("directory.fact.repeats")}
            help={t("directory.form.repeatsHelp")}
          >
            <select
              id={`${id}-repeats`}
              value={weeks}
              aria-describedby={`${id}-repeats-help`}
              onChange={(event) => setWeeks(Number(event.target.value))}
            >
              <option value={0}>{t("directory.repeats.no")}</option>
              {apart.map((count) => (
                <option key={count} value={count}>
                  {t("directory.repeats.every", { count })}
                </option>
              ))}
            </select>
          </Field>
        ) : null}
        {listing?.weeks ? (
          <Pick
            legend={t("directory.form.changes")}
            options={["one", "later"]}
            chosen={later ? "later" : "one"}
            say={(which) => t(`directory.repeats.${which}`)}
            onChoose={(which) => setLater(which === "later")}
          />
        ) : null}
        {audience === "adults-only" ? (
          <>
            <Pick
              legend={t("directory.fact.played")}
              options={["online", "person"]}
              chosen={meets ? "person" : "online"}
              say={(where) => t(`directory.find.${where}`)}
              onChoose={(where) => setMeets(where === "person")}
            />
            {meets ? (
              <Field
                id={`${id}-area`}
                label={t("directory.form.area")}
                help={t("directory.form.areaHelp")}
              >
                <input
                  id={`${id}-area`}
                  required
                  value={says.area ?? ""}
                  maxLength={MOST_IN_AREA}
                  aria-describedby={`${id}-area-help`}
                  onChange={(event) => set({ area: event.target.value })}
                />
              </Field>
            ) : null}
            {meets ? (
              <Field
                id={`${id}-address`}
                label={t("directory.form.address")}
                help={t("directory.form.addressHelp")}
              >
                <input
                  id={`${id}-address`}
                  value={address}
                  maxLength={MOST_IN_ADDRESS}
                  aria-describedby={`${id}-address-help`}
                  onChange={(event) => setAddress(event.target.value)}
                />
              </Field>
            ) : null}
          </>
        ) : null}
        <Pick
          legend={t("directory.fact.costs")}
          options={["free", "paid"]}
          chosen={costs ? "paid" : "free"}
          say={(which) => t(`directory.costs.${which}`)}
          onChoose={(which) => setCosts(which === "paid")}
        />
        {costs ? (
          <>
            <Field
              id={`${id}-price`}
              label={t("directory.form.price")}
              help={t("directory.form.priceHelp")}
            >
              <input
                id={`${id}-price`}
                required
                value={cost.price}
                maxLength={MOST_IN_PRICE}
                autoComplete="off"
                aria-describedby={`${id}-price-help`}
                onChange={(event) => set({ cost: { ...cost, price: event.target.value } })}
              />
            </Field>
            <Field
              id={`${id}-page`}
              label={t("directory.form.page")}
              help={t("directory.form.pageHelp")}
            >
              <input
                id={`${id}-page`}
                type="url"
                required
                value={cost.page}
                maxLength={MOST_IN_PAGE}
                autoComplete="off"
                aria-describedby={`${id}-page-help`}
                onChange={(event) => set({ cost: { ...cost, page: event.target.value } })}
              />
            </Field>
          </>
        ) : null}
        <Pick
          legend={t("directory.stream.title")}
          options={["no", "yes"]}
          chosen={streams ? "yes" : "no"}
          say={(which) => t(`directory.stream.${which}`)}
          onChoose={(which) => setStreams(which === "yes")}
        />
        {streams ? (
          <Field
            id={`${id}-stream`}
            label={t("directory.stream.page")}
            help={t("directory.stream.pageHelp")}
          >
            <input
              id={`${id}-stream`}
              type="url"
              required
              value={stream}
              maxLength={MOST_IN_PAGE}
              autoComplete="off"
              aria-describedby={`${id}-stream-help`}
              onChange={(event) => set({ stream: event.target.value })}
            />
          </Field>
        ) : null}
        <Field id={`${id}-minutes`} label={t("directory.fact.lasts")}>
          <select
            id={`${id}-minutes`}
            value={says.minutes}
            onChange={(event) => set({ minutes: Number(event.target.value) })}
          >
            {[...new Set([...lengths, says.minutes])]
              .sort((a, b) => a - b)
              .map((minutes) => (
                <option key={minutes} value={minutes}>
                  {t("directory.about", { long: words.long(minutes) })}
                </option>
              ))}
          </select>
        </Field>
        <Field
          id={`${id}-seats`}
          label={t("directory.form.seats")}
          help={t("directory.form.seatsHelp")}
        >
          <input
            id={`${id}-seats`}
            type="number"
            required
            min={2}
            max={MOST_SEATS}
            value={says.seats || ""}
            aria-describedby={`${id}-seats-help`}
            onChange={(event) => set({ seats: Number(event.target.value) })}
          />
        </Field>
        <Field
          id={`${id}-standby`}
          label={t("directory.form.standby")}
          help={t("directory.form.standbyHelp", { count: MOST_STANDBY })}
        >
          <input
            id={`${id}-standby`}
            type="number"
            required
            min={0}
            max={MOST_STANDBY}
            value={says.standby}
            aria-describedby={`${id}-standby-help`}
            onChange={(event) => set({ standby: Number(event.target.value) })}
          />
        </Field>
        <Pick
          legend={t("directory.fact.late")}
          options={["no", "yes"]}
          chosen={says.late ? "yes" : "no"}
          say={(one) => t(`directory.late.${one}`)}
          onChoose={(one) => set({ late: one === "yes" })}
        />
        <Pick
          legend={t("directory.form.check")}
          options={["no", "yes"]}
          chosen={says.lets_go ? "yes" : "no"}
          say={(one) => t(`directory.check.lets.${one}`)}
          onChoose={(one) => set({ lets_go: one === "yes" })}
        />
        <Pick
          legend={t("directory.fact.talking")}
          options={talkings}
          chosen={says.talking}
          say={(way) => t(`directory.talking.${way}`)}
          onChoose={(talking) => set({ talking })}
        />
        <Pick
          legend={t("directory.form.experience")}
          options={experiences}
          chosen={says.experience}
          say={(one) => t(`directory.experience.${one}`)}
          onChoose={(experience) => set({ experience })}
        />
        <Pick
          legend={t("directory.fact.taking")}
          options={takings}
          chosen={says.taking}
          say={(one) => t(`directory.taking.${one}`)}
          onChoose={(taking) => set({ taking })}
        />
        <fieldset className="spaces__choice">
          <legend className="hf-label">{t("directory.form.questions")}</legend>
          <p id={`${id}-questions-help`} className="hf-small board__muted">
            {t("directory.form.questionsHelp", { count: MOST_IN_QUESTION })}
          </p>
          {questions.map((question, at) => (
            <Field
              key={at}
              id={`${id}-question-${at}`}
              label={t("directory.form.question", { number: at + 1 })}
            >
              <input
                id={`${id}-question-${at}`}
                value={question}
                maxLength={MOST_IN_QUESTION}
                aria-describedby={`${id}-questions-help`}
                onChange={(event) => set({ questions: questions.with(at, event.target.value) })}
              />
            </Field>
          ))}
        </fieldset>
        <Field id={`${id}-language`} label={t("directory.fact.language")}>
          <select
            id={`${id}-language`}
            value={says.language}
            onChange={(event) => set({ language: event.target.value })}
          >
            <LanguageOptions also={says.language} />
          </select>
        </Field>
        <ComfortChoice
          help={t("directory.form.comfortHelp")}
          options={offers}
          chosen={says.comforts}
          onChange={(comforts) => set({ comforts })}
        />
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t(listing ? "directory.form.save" : "directory.form.go")}
          </Button>
          {listing ? (
            <Link
              to="/games/$listing"
              params={{ listing: listing.id }}
              className="hf-button hf-button--secondary"
            >
              {t("directory.form.keep")}
            </Link>
          ) : null}
        </div>
      </form>
      {place ? (
        <KeepTemplate
          at={place.at}
          publishes={kept.publishes}
          says={said}
          weeks={weeks}
          onKeep={kept.load}
        />
      ) : null}
    </div>
  );
}
