import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useList } from "../shared/formats";
import {
  fetchDiscordRoles,
  fetchRoleServers,
  fetchRolesOn,
  followDiscord,
  setMineFollow,
  stopFollowing,
} from "./api";
import { DiscordServers } from "./DiscordServers";
import type {
  DiscordRole,
  DiscordRolesView,
  DiscordServer,
  FollowingRole,
  RolePair,
  RolesSetUp,
  SpaceView,
} from "./generated/protocol";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import { Sure } from "./Sure";
import type { Change } from "./usePlace";
import { useRoleNames } from "./useRoleNames";

interface DiscordRolesPartProps {
  at: string;
  view: SpaceView;
  news: SpaceNews | undefined;
  change: Change;
}

/** One of the roles that can follow, as the key of its choice. */
const keyOf = (role: FollowingRole) => (role === "narrator" ? role : role.custom);

/** Roles that follow those on a Discord server: for everyone once it's on, and for an owner before (ADR 0187). */
export function DiscordRolesPart({ at, view, news, change }: DiscordRolesPartProps) {
  const { t } = useTranslation();
  const list = useList();
  const builtIn = useRoleNames(view.roles);
  const [now, setNow] = useState<DiscordRolesView>();
  const on = view.discord_roles;
  const shows = on === true || (on === false && view.changes_roles);
  useEffect(() => {
    if (!shows) return;
    let here = true;
    void fetchDiscordRoles(at).then((answer) => {
      if (here && answer.ok) setNow(answer.value);
    });
    return () => {
      here = false;
    };
  }, [at, shows, on, news]);
  if (!shows) return null;
  const named = (role: FollowingRole) =>
    role === "narrator"
      ? builtIn(role)
      : (view.roles.custom.find(({ id }) => id === role.custom)?.name ?? "");
  const from = on ? now?.on : undefined;
  const roles = from ? list(from.roles.map(named), "and") : "";
  return (
    <Part at="discord-roles" news={news} title={t("spaces.discordRoles.title")}>
      {from ? (
        <>
          <p>
            {roles
              ? t("spaces.discordRoles.on", { server: from.server, roles })
              : t("spaces.discordRoles.onNothing", { server: from.server })}
          </p>
          <Mine at={at} now={now} change={change} />
        </>
      ) : null}
      {now?.set_up ? (
        <>
          {on ? null : <p>{t("spaces.discordRoles.off")}</p>}
          <p>{t("spaces.discordRoles.setUp")}</p>
          {from && now.set_up.shut_out ? (
            <p role="alert" className="board__problem">
              {t("spaces.discordRoles.shutOut", { server: from.server })}
            </p>
          ) : null}
          {on ? <p>{t("spaces.discordRoles.other")}</p> : null}
          <Pairs at={at} setUp={now.set_up} on={on} named={named} change={change} />
          {on ? (
            <Sure
              lead={t("spaces.discordRoles.endLead")}
              ask={t("spaces.discordRoles.end")}
              sure={t("spaces.discordRoles.endSure")}
              onSure={() =>
                void change(
                  "discord-roles",
                  () => stopFollowing(at),
                  t("spaces.discordRoles.ended"),
                )
              }
            />
          ) : null}
        </>
      ) : null}
    </Part>
  );
}

interface MineProps {
  at: string;
  now: DiscordRolesView | undefined;
  change: Change;
}

/** Whether this person's own roles follow. */
function Mine({ at, now, change }: MineProps) {
  const { t } = useTranslation();
  if (!now) return null;
  const { mine, signs_in } = now;
  if (!mine && !signs_in) {
    return (
      <>
        <p>{t("spaces.discordRoles.add")}</p>
        <p>
          <Link to="/account">{t("spaces.discordRoles.toAccount")}</Link>
        </p>
      </>
    );
  }
  const said = t(mine ? "spaces.discordRoles.stopped" : "spaces.discordRoles.started");
  return (
    <>
      <p>{t(mine ? "spaces.discordRoles.mineOn" : "spaces.discordRoles.mineOff")}</p>
      <div className="board__buttons">
        <Button
          variant="secondary"
          onClick={() => void change("discord-roles", () => setMineFollow(at, !mine), said)}
        >
          {t(mine ? "spaces.discordRoles.stop" : "spaces.discordRoles.start")}
        </Button>
      </div>
    </>
  );
}

interface PairsProps {
  at: string;
  setUp: RolesSetUp;
  on: boolean;
  named: (role: FollowingRole) => string;
  change: Change;
}

/** Choosing the server, and then which of its roles gives each one here. */
function Pairs({ at, setUp, on, named, change }: PairsProps) {
  const { t } = useTranslation();
  const id = useId();
  const [server, setServer] = useState<DiscordServer>();
  const [there, setThere] = useState<DiscordRole[]>([]);
  // Which role on Discord gives each one here, by its key.
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const [none, setNone] = useState(false);
  // Closes the list once it's saved.
  const [saved, setSaved] = useState(0);

  const look = () => {
    setServer(undefined);
    return fetchRoleServers(at);
  };
  const open = async (picked: DiscordServer) => {
    const answer = await fetchRolesOn(at, picked.id);
    if (answer.ok) {
      const ids = answer.value.map((role) => role.id);
      const kept = setUp.pairs.filter(({ from }) => ids.includes(from.id));
      setChosen(Object.fromEntries(kept.map(({ role, from }) => [keyOf(role), from.id])));
      setThere(answer.value);
      setServer(picked);
      setNone(false);
    }
    return answer;
  };
  const save = async (picked: DiscordServer) => {
    const pairs: RolePair[] = setUp.can.flatMap((role) => {
      const from = chosen[keyOf(role)];
      return from ? [{ role, from }] : [];
    });
    setNone(pairs.length === 0);
    if (pairs.length === 0) return;
    const done = await change(
      "discord-roles",
      () => followDiscord(at, { server: picked.id, pairs }),
      t("spaces.discordRoles.saved", { server: picked.name }),
    );
    if (!done) return;
    setServer(undefined);
    setSaved(saved + 1);
  };
  return (
    <DiscordServers
      key={saved}
      choose={t(on ? "spaces.discordRoles.change" : "spaces.discordRoles.choose")}
      look={look}
      see={(name) => t("spaces.discordRoles.see", { server: name })}
      open={open}
      note={server && there.length === 0 ? t("spaces.discordRoles.noRoles") : undefined}
      invite={setUp.invite}
    >
      {server && there.length > 0 ? (
        <>
          {setUp.can.map((role) => {
            const key = keyOf(role);
            return (
              <div key={key} className="board__field">
                <label htmlFor={`${id}-${key}`}>
                  {t("spaces.discordRoles.who", { role: named(role) })}
                </label>
                <select
                  id={`${id}-${key}`}
                  value={chosen[key] ?? ""}
                  onChange={(event) => setChosen({ ...chosen, [key]: event.target.value })}
                >
                  <option value="">{t("spaces.discordRoles.nobody")}</option>
                  {there.map((each) => (
                    <option key={each.id} value={each.id}>
                      {t("spaces.discordRoles.having", { name: each.name })}
                    </option>
                  ))}
                </select>
              </div>
            );
          })}
          {none ? (
            <p role="alert" className="board__problem">
              {t("spaces.discordRoles.none")}
            </p>
          ) : null}
          <div className="board__buttons">
            <Button onClick={() => void save(server)}>{t("spaces.discordRoles.save")}</Button>
          </div>
        </>
      ) : null}
    </DiscordServers>
  );
}
