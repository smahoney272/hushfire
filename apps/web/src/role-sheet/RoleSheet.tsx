import type { Name } from "@hushfire/engine";
import type { Exact, NightSlot, RoleSheet as Sheet } from "@hushfire/engine/board";
import { useTranslation } from "react-i18next";
import { ModifierList } from "../game/ModifierList";
import { ExactRules } from "../game/ExactRules";
import type { Wording } from "../game/wording";
import { RolePicture } from "./RolePicture";

interface RoleSheetProps {
  sheet: Sheet;
  /** The game, for its pack's pictures. */
  game: string;
  wording: Wording;
  /** Whether to add what each role is asked at night, for the Narrator. */
  narrator: boolean;
}

/** A game's roles, grouped, with what each does, its night order and the rules it shows. */
export function RoleSheet({ sheet, game, wording, narrator }: RoleSheetProps) {
  const { t } = useTranslation();
  const role = (name: Name) => wording.name("role", name);
  return (
    <>
      <section aria-labelledby="role-sheet-roles" className="role-sheet__section">
        <h2 id="role-sheet-roles" className="hf-heading">
          {t("roleSheet.roles")}
        </h2>
        {sheet.groups.map((group, at) => (
          <Group
            key={group.name}
            shape={at}
            id={`role-sheet-group-${group.name}`}
            title={wording.name(sheet.groupedBy, group.name)}
            roles={group.roles}
            role={role}
            exact={sheet.exact.roles}
            game={game}
            wording={wording}
          />
        ))}
        {sheet.dropIns?.length ? (
          <Group
            id="role-sheet-drop-ins"
            shape={sheet.groups.length}
            title={t("roleSheet.dropIns")}
            roles={sheet.dropIns}
            role={role}
            exact={sheet.exact.roles}
            game={game}
            wording={wording}
          />
        ) : null}
      </section>
      {sheet.nights ? (
        <section aria-labelledby="role-sheet-nights" className="role-sheet__section">
          <h2 id="role-sheet-nights" className="hf-heading">
            {t("roleSheet.nights.title")}
          </h2>
          <Night
            title={t("roleSheet.nights.first")}
            slots={sheet.nights.first}
            role={role}
            wording={wording}
            narrator={narrator}
          />
          <Night
            title={t("roleSheet.nights.later")}
            slots={sheet.nights.later}
            role={role}
            wording={wording}
            narrator={narrator}
          />
        </section>
      ) : null}
      {sheet.rules?.length ? (
        <section aria-labelledby="role-sheet-rules" className="role-sheet__section">
          <h2 id="role-sheet-rules" className="hf-heading">
            {t("roleSheet.rules")}
          </h2>
          <ul className="role-sheet__rules">
            {sheet.rules.map((rule, at) => (
              <Rule
                key={rule}
                number={at + 1}
                rule={rule}
                exact={sheet.exact.rules[rule]}
                wording={wording}
              />
            ))}
          </ul>
        </section>
      ) : null}
      {sheet.modifiers?.length ? (
        <section aria-labelledby="role-sheet-modifiers" className="role-sheet__section">
          <h2 id="role-sheet-modifiers" className="hf-heading">
            {t("roleSheet.modifiers")}
          </h2>
          <ModifierList modifiers={sheet.modifiers} wording={wording} />
        </section>
      ) : null}
    </>
  );
}

interface RuleProps {
  number: number;
  rule: Name;
  exact: Exact | undefined;
  wording: Wording;
}

/** A rule the setup shows, whichever roles are in play. */
function Rule({ number, rule, exact, wording }: RuleProps) {
  const { t } = useTranslation();
  const words = wording.optional(`rule-${rule}`) ?? rule;
  return (
    <li>
      {words}
      {exact ? (
        <ExactRules of={t("exactRules.rule", { number })} abilities={[exact]} wording={wording} />
      ) : null}
    </li>
  );
}

interface GroupProps {
  id: string;
  /** Which group it is, from 0. */
  shape: number;
  title: string;
  roles: Name[];
  role: (name: Name) => string;
  exact: Sheet["exact"]["roles"];
  game: string;
  wording: Wording;
}

/** One group of roles, each with what it does. */
function Group({ id, shape, title, roles, role, exact, game, wording }: GroupProps) {
  return (
    <section aria-labelledby={id}>
      <h3 id={id} className="hf-subheading">
        {title}
      </h3>
      <ul className="role-sheet__roles">
        {roles.map((name) => {
          const help = wording.help("role", name);
          const abilities = exact[name];
          return (
            <li key={name} className="role-sheet__role">
              <RolePicture game={game} role={name} wording={wording} group={shape} />
              <strong className="role-sheet__name">{role(name)}</strong>
              {help ? <p>{help}</p> : null}
              {abilities ? (
                <ExactRules of={role(name)} abilities={abilities} wording={wording} open={!help} />
              ) : null}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

interface NightProps {
  title: string;
  slots: NightSlot[];
  role: (name: Name) => string;
  wording: Wording;
  narrator: boolean;
}

/** One night's order: who wakes, in turn, and for the Narrator what each is asked. */
function Night({ title, slots, role, wording, narrator }: NightProps) {
  const { t } = useTranslation();
  return (
    <section aria-label={title}>
      <h3 className="hf-subheading">{title}</h3>
      {slots.length === 0 ? (
        <p>{t("roleSheet.nights.nobody")}</p>
      ) : (
        <ol className="role-sheet__night">
          {slots.map((slot, at) => (
            <li key={at}>
              {slot.planning ? t("roleSheet.nights.planning") : wording.list(slot.roles.map(role))}
              {narrator
                ? slot.roles.map((name) => {
                    const asked = wording.optional(`night-choice-${name}`);
                    return asked ? (
                      <p key={name} className="role-sheet__asked hf-small">
                        {t("roleSheet.nights.asked", { role: role(name), asked })}
                      </p>
                    ) : null;
                  })
                : null}
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
