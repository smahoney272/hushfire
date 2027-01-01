import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { createWording, gameTitle } from "../../game/wording";
import type { Packs } from "../api";
import type { Base, NewRole, Recipe, RecipeProblem } from "../generated/maker";
import { OfferPack, type Looked } from "../OfferPack";
import { fetchBases, makePack } from "./api";
import { dropDraft, keepDraft, newRecipe, newRole, readDrafts } from "./drafts";
import { RoleForm } from "./RoleForm";
import { withTeams } from "./rules";
import "../../board/board.css";
import "../../console/console.css";

/** The most new roles a pack can have. */
const mostRoles = 12;
const ratings = ["everyone", "teen", "adult"] as const;

interface PackMakerProps<Reason> {
  packs: Packs<Reason>;
  /** Says why the server wouldn't. */
  explain: (reason: Reason) => string;
  onInstalled: (name: string) => void;
}

/** Makes a pack of new roles for a game that comes with the app (docs/adr/0104-the-role-maker.md). */
export function PackMaker<Reason extends string>(props: PackMakerProps<Reason>) {
  const { t } = useTranslation();
  const [bases, setBases] = useState<Base[] | "failed">();
  useEffect(() => {
    let live = true;
    void fetchBases().then((found) => {
      if (live) setBases(found ?? "failed");
    });
    return () => {
      live = false;
    };
  }, []);
  if (bases === undefined) return <p role="status">{t("console.loading")}</p>;
  const [first] = bases === "failed" ? [] : bases;
  if (bases === "failed" || !first) {
    return (
      <p role="alert" className="board__problem">
        {t("maker.offline")}
      </p>
    );
  }
  return <Making {...props} bases={bases} first={first} />;
}

function Making<Reason extends string>({
  packs,
  explain,
  onInstalled,
  bases,
  first,
}: PackMakerProps<Reason> & { bases: Base[]; first: Base }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const fresh = () => newRecipe(first.game, first.teams[0] ?? "");
  const [drafts, setDrafts] = useState(readDrafts);
  const [recipe, setRecipe] = useState<Recipe>(() => drafts[0] ?? fresh());
  const [kept, setKept] = useState(true);
  const [making, setMaking] = useState(false);
  const [looked, setLooked] = useState<Looked>();
  const [problem, setProblem] = useState<string>();
  const roles = useRef<HTMLHeadingElement>(null);

  const base = bases.find(({ game }) => game === recipe.base) ?? first;
  const wording = createWording(() => "", base.game, i18n.language);
  const teams = base.teams.map((team) => ({ id: team, name: wording.name("team", team) }));

  const open = (next: Recipe) => {
    setRecipe(next);
    setLooked(undefined);
    setProblem(undefined);
  };
  const change = (part: Partial<Recipe>) => {
    const next = { ...recipe, ...part };
    open(next);
    setKept(keepDraft(next));
    setDrafts(readDrafts());
  };
  const changeRole = (at: number, role: NewRole) => change({ roles: recipe.roles.with(at, role) });
  const startFrom = (game: string) => {
    const teams = bases.find((one) => one.game === game)?.teams ?? [];
    const [team = ""] = teams;
    const fits = (wanted: string) => (teams.includes(wanted) ? wanted : team);
    // Another game has teams of its own.
    const roles = recipe.roles.map((role) => ({
      ...role,
      team: fits(role.team),
      abilities: role.abilities.map((one) =>
        one.is === "rule"
          ? { ...one, ...withTeams(one, fits) }
          : "team" in one
            ? { ...one, team: fits(one.team) }
            : one,
      ),
    }));
    change({ base: game, roles });
  };

  const make = async () => {
    if (making) return;
    setProblem(undefined);
    setLooked(undefined);
    setMaking(true);
    const failed = (words: string) => {
      setMaking(false);
      setProblem(words);
    };
    const has = await packs.installed();
    if (!has.ok) {
      failed(explain(has.reason));
      return;
    }
    // Any change can be a big one, so each release is the next whole number.
    const now = has.value.find((pack) => pack.id === recipe.id)?.version;
    const release = now === undefined ? 1 : Number.parseInt(now, 10) + 1;
    const made = await makePack({ ...recipe, release });
    if ("problem" in made) {
      failed(sayProblem(made.problem));
      return;
    }
    const answer = await packs.check(made.zip);
    if (!answer.ok) {
      failed(explain(answer.reason));
      return;
    }
    setMaking(false);
    // What the compiler only warns of names files they never see.
    const problems = answer.value.problems.filter(({ stops }) => stops);
    setLooked({ file: made.zip, report: { ...answer.value, problems } });
  };
  const sayProblem = (wrong: RecipeProblem | undefined) => {
    if (!wrong) return t("maker.offline");
    if (!("role" in wrong)) return t(`maker.problem.${wrong.why}`);
    const name = recipe.roles[wrong.role]?.name.trim();
    return t(`maker.problem.${wrong.why}`, {
      name: name === undefined || name === "" ? t("maker.unnamed") : name,
    });
  };

  const started = drafts.some((draft) => draft.id === recipe.id);
  return (
    <>
      {drafts.length > 0 ? (
        <section className="console__part">
          <div className="board__field">
            <label htmlFor={`${id}-draft`}>{t("maker.draft")}</label>
            <p id={`${id}-draftHelp`} className="hf-small board__muted">
              {t("maker.draftHelp")}
            </p>
            <select
              id={`${id}-draft`}
              value={started ? recipe.id : ""}
              aria-describedby={`${id}-draftHelp`}
              onChange={(event) =>
                open(drafts.find((draft) => draft.id === event.target.value) ?? fresh())
              }
            >
              <option value="">{t("maker.newOne")}</option>
              {drafts.map((draft) => (
                <option key={draft.id} value={draft.id}>
                  {draft.name.trim() || t("maker.unnamedPack")}
                </option>
              ))}
            </select>
          </div>
          {started ? (
            <Forget
              key={recipe.id}
              name={recipe.name.trim() || t("maker.unnamedPack")}
              onForget={() => {
                dropDraft(recipe.id);
                setDrafts(readDrafts());
                open(fresh());
              }}
            />
          ) : null}
        </section>
      ) : null}
      {kept ? null : (
        <p role="alert" className="board__problem">
          {t("maker.notKept")}
        </p>
      )}
      <section className="console__part">
        <div className="board__field">
          <label htmlFor={`${id}-name`}>{t("maker.name")}</label>
          <input
            id={`${id}-name`}
            value={recipe.name}
            maxLength={40}
            autoComplete="off"
            onChange={(event) => change({ name: event.target.value })}
          />
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-base`}>{t("maker.base")}</label>
          <p id={`${id}-baseHelp`} className="hf-small board__muted">
            {t("maker.baseHelp")}
          </p>
          <select
            id={`${id}-base`}
            value={base.game}
            aria-describedby={`${id}-baseHelp`}
            onChange={(event) => startFrom(event.target.value)}
          >
            {bases.map(({ game }) => (
              <option key={game} value={game}>
                {gameTitle(game, i18n.language)}
              </option>
            ))}
          </select>
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-rating`}>{t("packs.rating")}</label>
          <select
            id={`${id}-rating`}
            value={recipe.rating}
            onChange={(event) => {
              const rating = ratings.find((one) => one === event.target.value);
              if (rating) change({ rating });
            }}
          >
            {ratings.map((rating) => (
              <option key={rating} value={rating}>
                {t(`game.rating.${rating}`)}
              </option>
            ))}
          </select>
        </div>
      </section>

      <h2 ref={roles} tabIndex={-1} className="hf-heading">
        {t("maker.roles")}
      </h2>
      {recipe.roles.map((role, at) => (
        <RoleForm
          key={role.id}
          role={role}
          teams={teams}
          onChange={(next) => changeRole(at, next)}
          onRemove={
            recipe.roles.length > 1
              ? () => {
                  change({ roles: recipe.roles.filter(({ id }) => id !== role.id) });
                  // The button they pressed is gone.
                  roles.current?.focus();
                }
              : undefined
          }
        />
      ))}
      <div className="board__buttons">
        {recipe.roles.length < mostRoles ? (
          <Button
            onClick={() => change({ roles: [...recipe.roles, newRole(base.teams[0] ?? "")] })}
          >
            {t("maker.another")}
          </Button>
        ) : null}
        <Button variant="primary" aria-disabled={making} onClick={() => void make()}>
          {t("maker.make")}
        </Button>
      </div>
      <p role="status">{making ? t("maker.making") : null}</p>
      {problem ? (
        <p role="alert" className="board__problem">
          {problem}
        </p>
      ) : null}
      {looked ? (
        <section className="console__part">
          <OfferPack
            looked={looked}
            packs={packs}
            inSpace
            explain={explain}
            onInstalled={onInstalled}
          />
          <Download file={looked.file} />
        </section>
      ) : null}
    </>
  );
}

/** Deletes what's on this device of a pack, once they're sure. */
function Forget({ name, onForget }: { name: string; onForget: () => void }) {
  const { t } = useTranslation();
  const [sure, setSure] = useState(false);
  return (
    <>
      {sure ? <p>{t("maker.forgetMeans")}</p> : null}
      <div className="board__buttons">
        <Button onClick={() => (sure ? onForget() : setSure(true))}>
          {t(sure ? "maker.forgetSure" : "maker.forget", { name })}
        </Button>
        {sure ? <Button onClick={() => setSure(false)}>{t("packs.keep")}</Button> : null}
      </div>
    </>
  );
}

/** The pack's files, for someone who wants to carry on by hand or has no space to add it to. */
function Download({ file }: { file: File }) {
  const { t } = useTranslation();
  const [address, setAddress] = useState<string>();
  useEffect(() => {
    const made = URL.createObjectURL(file);
    // eslint-disable-next-line react-hooks/set-state-in-effect -- the address has to be let go of too
    setAddress(made);
    return () => URL.revokeObjectURL(made);
  }, [file]);
  return (
    <div className="board__buttons">
      <a href={address} download={file.name} className="hf-button hf-button--secondary">
        {t("maker.download")}
      </a>
    </div>
  );
}
