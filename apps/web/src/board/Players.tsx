import type {
  Detail,
  Fact,
  FactValue,
  Narrator,
  NarratorSeat,
  SeatId,
  Table,
  ToldTruth,
} from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { RoleRules } from "../game/RoleRules";
import { statesFor, statesInWords, statesOf } from "../game/states";
import { fromProjection } from "../table/model";
import { TableViews } from "../table/TableViews";
import { ExtraTime } from "./ExtraTime";
import type { BoardTools } from "./NarratorBoard";
import { PlayerStates } from "./PlayerStates";
import { seatRecords } from "./records";
import { conflictsIn, goesAgainst } from "./conflicts";
import { deathHidden, deathUntold, RevealDeath } from "./RevealDeath";
import type { OnPhones } from "./telling";

const fact = (facts: FactValue[], name: Fact): Detail | undefined =>
  facts.find((f) => f.fact === name)?.value;

/** The name a fact holds, such as a role. */
const named = (value: Detail | undefined): string | undefined =>
  typeof value === "object" && "name" in value ? value.name : undefined;

interface PlayersProps {
  table: Table;
  narrator: Narrator;
  /** Seats whose player isn't connected. */
  away: SeatId[];
  /** At a real table, the seats whose player has the game on a phone. */
  phones: OnPhones;
  tools: BoardTools;
  /** What the Narrator has noted about a seat, with room for more. */
  notes: (seat: SeatId) => ReactNode;
}

/** Whether a seat is really alive, which the Narrator knows before it's announced. */
function trulyAlive(narrator: Narrator, seat: SeatId): boolean {
  const value = fact(narrator.seats.find((s) => s.seat === seat)?.facts ?? [], "alive");
  return typeof value === "object" && "yes-no" in value ? value["yes-no"] : true;
}

/** Everyone at the table, with the truth about each, as a circle or a list. */
export function Players({ table, narrator, away, phones, tools, notes }: PlayersProps) {
  const { t } = useTranslation();
  const { wording, seatName } = tools;
  const model = fromProjection(table, {
    name: seatName,
    alive: (seat) => trulyAlive(narrator, seat),
    status: (known, state) => {
      const facts = narrator.seats.find((s) => s.seat === known.seat)?.facts ?? [];
      const role = named(fact(facts, "role"));
      const alive = state !== "dead";
      // A death an ability hid stays hidden until something reveals it; any other is announced
      // in its time, such as at dawn.
      const life =
        alive === known.alive
          ? t(alive ? "status.alive" : "status.dead")
          : alive
            ? t("board.players.secretlyAlive")
            : deathHidden(facts)
              ? t("board.players.hiddenDead")
              : t("board.players.secretlyDead");
      return [
        role && wording.name("role", role),
        life,
        state === "on-the-block" && t("status.on-the-block"),
        ...statesInWords(known, wording),
        ...known.badges.map(wording.say),
        away.includes(known.seat) && t("board.players.away"),
        phones.has(known.seat) && t("board.players.phone"),
      ]
        .filter(Boolean)
        .join(" · ");
    },
  });
  const living = model.seats.filter((s) => s.state !== "dead").length;
  return (
    <section className="board__players" aria-labelledby="board-players">
      <h2 id="board-players" className="hf-heading">
        {t("board.players.title")}
      </h2>
      {/* The list first: a narrow circle shows only names, and the Narrator needs every role. */}
      <TableViews
        model={model}
        game={tools.game}
        level={3}
        initial="list"
        onMove={
          table.status === "playing"
            ? (seat, after) => tools.act({ move: { seat, after } })
            : undefined
        }
        markers={
          table.status === "playing"
            ? {
                all: statesFor(tools.game).map((id) => ({ id, name: wording.name("state", id) })),
                on: (seat) => {
                  const known = table.seats.find((s) => s.seat === seat);
                  return known ? statesOf(known) : [];
                },
                change: (seat, state, on) => tools.act({ "set-state": { seat, state, on } }),
              }
            : undefined
        }
        centre={
          <span className="circle__fire-text">
            {t("table.living", { alive: living, seats: model.seats.length })}
          </span>
        }
        detail={(chosen) => {
          const seat = narrator.seats.find((s) => s.seat === chosen.seat);
          return seat ? (
            <section className="board__player hf-paper" aria-label={chosen.name}>
              <Player
                night={narrator.night !== undefined}
                seat={seat}
                alive={trulyAlive(narrator, seat.seat)}
                table={table}
                tools={tools}
              />
              {notes(seat.seat)}
            </section>
          ) : null;
        }}
      />
      {table.status === "playing" && tools.join ? (
        <SeatSomeone table={table} join={tools.join} tools={tools} />
      ) : null}
    </section>
  );
}

/** Where a seat can sit: first, or after one of the others, in table order. */
function WhereToSit({ label, table, not, value, onChange, tools }: WhereProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="board__field">
      <label htmlFor={id}>{label}</label>
      <select id={id} value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="first">{t("board.seats.first")}</option>
        {table.seats
          .filter((s) => s.seat !== not)
          .map((s) => (
            <option key={s.seat} value={s.seat}>
              {t("board.seats.after", { name: tools.seatName(s.seat) })}
            </option>
          ))}
      </select>
    </div>
  );
}

interface WhereProps {
  label: string;
  table: Table;
  /** The seat being moved, which can't sit after itself. */
  not?: SeatId;
  /** `first`, or the seat they sit after. */
  value: string;
  onChange: (value: string) => void;
  tools: BoardTools;
}

/** The seat a choice of where to sit means, or `null` for first. */
const afterOf = (value: string): SeatId | null => (value === "first" ? null : Number(value));

/** Seats someone new, such as a traveller. They get a role from the corrections. */
function SeatSomeone({ table, join, tools }: { table: Table; join: Joining; tools: BoardTools }) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState("");
  const last = table.seats.at(-1)?.seat;
  const [where, setWhere] = useState(last === undefined ? "first" : String(last));
  const [problem, setProblem] = useState<string>();
  return (
    <details className="board__more">
      <summary>{t("board.seats.title")}</summary>
      <form
        className="board__fix"
        onSubmit={(event) => {
          event.preventDefault();
          const trimmed = name.trim();
          if (!trimmed) setProblem(t("board.seats.noName"));
          else if (tools.names.includes(trimmed)) {
            setProblem(t("board.seats.twice", { name: trimmed }));
          } else {
            setProblem(undefined);
            setName("");
            join(trimmed, afterOf(where));
          }
        }}
      >
        <div className="board__field">
          <label htmlFor={id}>{t("board.seats.name")}</label>
          <input
            id={id}
            value={name}
            autoComplete="off"
            onChange={(e) => setName(e.target.value)}
          />
        </div>
        <WhereToSit
          label={t("board.seats.where")}
          table={table}
          value={where}
          onChange={setWhere}
          tools={tools}
        />
        {problem ? (
          <p role="alert" className="board__problem">
            {problem}
          </p>
        ) : null}
        <Button type="submit">{t("board.seats.seat")}</Button>
      </form>
    </details>
  );
}

type Joining = (name: string, after: SeatId | null) => void;

/** Moves a player to sit somewhere else. */
function MoveSeat({ seat, table, tools }: FixProps) {
  const { t } = useTranslation();
  const at = table.seats.findIndex((s) => s.seat === seat);
  const before = at > 0 ? table.seats[at - 1]?.seat : undefined;
  const [where, setWhere] = useState(before === undefined ? "first" : String(before));
  return (
    <form
      className="board__fix"
      onSubmit={(event) => {
        event.preventDefault();
        tools.act({ move: { seat, after: afterOf(where) } });
      }}
    >
      <WhereToSit
        label={t("board.seats.moveWhere", { name: tools.seatName(seat) })}
        table={table}
        not={seat}
        value={where}
        onChange={setWhere}
        tools={tools}
      />
      <Button type="submit" disabled={where === (before === undefined ? "first" : String(before))}>
        {t("board.seats.move")}
      </Button>
    </form>
  );
}

interface PlayerProps {
  /** Whether it's night, when nobody has been told of its deaths yet. */
  night: boolean;
  seat: NarratorSeat;
  alive: boolean;
  table: Table;
  tools: BoardTools;
}

/** The corrections that can have a reason. */
const canSayWhy = (action: Action) =>
  typeof action === "object" &&
  ["set-alive", "set-state", "set-role", "tell-role"].some((kind) => kind in action);

/** One player: what they know, cards to show them, and corrections. */
function Player({ night, seat, alive, table, tools }: PlayerProps) {
  const { t } = useTranslation();
  const id = useId();
  const { players, wording, seatName, act, show } = tools;
  const name = seatName(seat.seat);
  const role = named(fact(seat.facts, "role"));
  const team = named(fact(seat.facts, "team"));
  const item = (i: number) => show({ kind: "told", seat: seat.seat, items: [i] });
  const records = seatRecords(seat.facts);
  const shown = table.seats.find((s) => s.seat === seat.seat);
  const untold = shown !== undefined && deathUntold(alive, shown.alive, night);
  const [why, setWhy] = useState("");
  const correct = (action: Action) => {
    act(why.trim() && canSayWhy(action) ? { because: { action, why } } : action);
    setWhy("");
  };
  const correcting = { ...tools, act: correct };
  return (
    <div className="board__detail">
      {team ? <p>{t("board.players.team", { team: wording.name("team", team) })}</p> : null}
      {role && tools.game ? (
        <div className="hf-small">
          <RoleRules game={tools.game} role={role} wording={wording} />
        </div>
      ) : null}
      <h3 className="hf-subheading">{t("board.players.knows")}</h3>
      {seat.told.length === 0 ? <p>{t("board.players.nothing")}</p> : null}
      <ul className="board__told">
        {seat.told.map((entry, i) => (
          <li key={i}>
            <span>
              {wording.told(seat.seat, entry.told)}
              {entry.correct ? null : <strong> {t("board.players.untrue")}</strong>}
            </span>
            {players === "here" ? (
              <Button
                onClick={() => item(i)}
                aria-label={t("board.players.showLabel", {
                  name,
                  told: wording.told(seat.seat, entry.told),
                })}
              >
                {t("board.players.show")}
              </Button>
            ) : null}
          </li>
        ))}
      </ul>
      {(tools.hints ? conflictsIn(seat.told) : []).map(({ about, fact, values }) => (
        <p key={JSON.stringify([about, fact])} className="board__conflict">
          {t(`board.players.conflict.${fact}`, {
            name,
            about: seatName(about),
            told: wording.list(values.map((value) => wording.name(fact, value))),
          })}
        </p>
      ))}
      {records.length > 0 ? (
        <>
          <h3 className="hf-subheading">{t("board.players.records")}</h3>
          <ul className="board__told">
            {records.map((record) => (
              <li key={record.key}>{wording.say(record)}</li>
            ))}
          </ul>
        </>
      ) : null}
      {table.status === "playing" ? (
        <details className="board__more">
          <summary>{t("board.extraTime.title")}</summary>
          <ExtraTime players={[{ seat: seat.seat, name, now: seat.extraTime ?? 0 }]} act={act} />
        </details>
      ) : null}
      {table.status === "playing" ? (
        <details className="board__more">
          <summary>{t("board.fix.title")}</summary>
          <div className="board__field">
            <label htmlFor={`${id}-why`}>{t("board.fix.why")}</label>
            <p id={`${id}-why-help`} className="hf-small board__muted">
              {t("board.fix.whyHelp")}
            </p>
            <input
              id={`${id}-why`}
              value={why}
              maxLength={200}
              autoComplete="off"
              aria-describedby={`${id}-why-help`}
              onChange={(event) => setWhy(event.target.value)}
            />
          </div>
          {shown ? <PlayerStates seat={shown} tools={correcting} /> : null}
          {deathHidden(seat.facts) || untold ? (
            <RevealDeath
              name={name}
              onReveal={() => act({ "reveal-death": { seat: seat.seat } })}
            />
          ) : null}
          <Button onClick={() => correct({ "set-alive": { seat: seat.seat, alive: !alive } })}>
            {t(alive ? "board.fix.dead" : "board.fix.alive", { name })}
          </Button>
          {table.roles.length > 0 ? (
            <>
              <ChangeRole
                seat={seat.seat}
                role={role}
                team={team}
                table={table}
                tools={correcting}
              />
              <TellRole seat={seat.seat} told={seat.told} table={table} tools={correcting} />
            </>
          ) : null}
          <MoveSeat seat={seat.seat} table={table} tools={tools} />
          <Button onClick={() => act({ leave: { seat: seat.seat } })}>
            {t("board.seats.leave", { name })}
          </Button>
        </details>
      ) : null}
    </div>
  );
}

interface FixProps {
  seat: SeatId;
  table: Table;
  tools: BoardTools;
}

interface ChangeRoleProps extends FixProps {
  role: string | undefined;
  team: string | undefined;
}

function ChangeRole({ seat, role, team, table, tools }: ChangeRoleProps) {
  const { t } = useTranslation();
  const { dropIns, teams, wording } = tools;
  // A newcomer can be given one of the setup's drop-in roles, on whichever side the Narrator
  // chooses (ADR 0034).
  const roles = [
    ...table.roles,
    ...dropIns.map((d) => d.role).filter((r) => !table.roles.includes(r)),
  ];
  const [chosen, setChosen] = useState(role ?? roles[0] ?? "");
  const dropIn = dropIns.find((d) => d.role === chosen);
  const [side, setSide] = useState(dropIn && team ? team : dropIn?.team);
  const [tell, setTell] = useState(true);
  const sideId = useId();
  const choose = (next: string) => {
    setChosen(next);
    setSide(dropIns.find((d) => d.role === next)?.team);
  };
  const same = chosen === role && (!dropIn || side === team);
  return (
    <form
      className="board__fix"
      onSubmit={(event) => {
        event.preventDefault();
        const given = dropIn && side ? { team: side } : {};
        tools.act({ "set-role": { seat, role: chosen, tell, ...given } });
      }}
    >
      <RoleChoice
        label={t("board.fix.role", { name: tools.seatName(seat) })}
        roles={roles}
        value={chosen}
        onChange={choose}
        tools={tools}
      />
      {dropIn ? (
        <div className="board__field">
          <label htmlFor={sideId}>{t("board.fix.side", { name: tools.seatName(seat) })}</label>
          <select id={sideId} value={side} onChange={(e) => setSide(e.target.value)}>
            {teams.map((id) => (
              <option key={id} value={id}>
                {wording.name("team", id)}
              </option>
            ))}
          </select>
        </div>
      ) : null}
      <label className="board__check">
        <input type="checkbox" checked={tell} onChange={(e) => setTell(e.target.checked)} />
        {t("board.fix.tellThem")}
      </label>
      <Button type="submit" disabled={same}>
        {t("board.fix.change")}
      </Button>
    </form>
  );
}

function TellRole({ seat, told, table, tools }: FixProps & { told: ToldTruth[] }) {
  const { t } = useTranslation();
  const id = useId();
  const { seatName, act } = tools;
  const others = table.seats.filter((s) => s.seat !== seat);
  const [about, setAbout] = useState(others[0]?.seat ?? 0);
  const [role, setRole] = useState(table.roles[0] ?? "");
  const against = (tools.hints ? goesAgainst(told, about, role) : []).map((other) =>
    tools.wording.name("role", other),
  );
  return (
    <form
      className="board__fix"
      onSubmit={(event) => {
        event.preventDefault();
        act({ "tell-role": { seat, about, role } });
      }}
    >
      <div className="board__field">
        <label htmlFor={id}>{t("board.fix.tellAbout", { name: seatName(seat) })}</label>
        <select id={id} value={about} onChange={(e) => setAbout(Number(e.target.value))}>
          {others.map((s) => (
            <option key={s.seat} value={s.seat}>
              {seatName(s.seat)}
            </option>
          ))}
        </select>
      </div>
      <RoleChoice
        label={t("board.fix.tellRole")}
        roles={table.roles}
        value={role}
        onChange={setRole}
        tools={tools}
      />
      <p role="status" className="board__conflict">
        {against.length > 0
          ? t("board.fix.against", {
              name: seatName(seat),
              about: seatName(about),
              told: tools.wording.list(against),
            })
          : null}
      </p>
      <Button type="submit">{t("board.fix.tell")}</Button>
    </form>
  );
}

interface RoleChoiceProps {
  label: string;
  roles: string[];
  value: string;
  onChange: (role: string) => void;
  tools: BoardTools;
}

function RoleChoice({ label, roles, value, onChange, tools }: RoleChoiceProps) {
  const id = useId();
  return (
    <div className="board__field">
      <label htmlFor={id}>{label}</label>
      <select id={id} value={value} onChange={(e) => onChange(e.target.value)}>
        {roles.map((role) => (
          <option key={role} value={role}>
            {tools.wording.name("role", role)}
          </option>
        ))}
      </select>
    </div>
  );
}
