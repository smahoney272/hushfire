import { Button, useAnnounce } from "@hushfire/ui";
import { useLocation } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Notices } from "../console/generated/protocol";
import { instance } from "../instance";
import { askServer } from "../shared/ask";

/** How often the server is asked, in milliseconds. */
const EVERY = 60_000;
/** How long after its time a restart is still said to be happening, if the server stays silent. */
const GIVEN_UP = 15 * 60_000;
/** Which announcement this device has hidden. */
const HIDDEN = "hushfire.announcement-hidden.v1";

/** What the server said, and the restart's time by this device's clock. */
interface Told {
  announcement: Notices["announcement"];
  restart: { id: string; at: number } | null;
}

async function ask(): Promise<Told | undefined> {
  const answer = await askServer<Partial<Notices> | null, unknown>("/api/notices");
  // Something else on the network can answer in the server's place.
  if (!answer.ok || !answer.value || typeof answer.value !== "object") return undefined;
  const { announcement, restart } = answer.value;
  if (announcement === undefined || restart === undefined) return undefined;
  return {
    announcement,
    restart: restart && { id: restart.id, at: Date.now() + restart.seconds * 1000 },
  };
}

/**
 * What operators tell everyone: an announcement, which can be hidden, and a countdown to a restart.
 * Games go on around it, so it takes no focus. If the server stops answering, it goes on saying what
 * it last heard, because that's what a restart looks like.
 */
export function NoticesToAll() {
  const { t } = useTranslation();
  const say = useAnnounce();
  const here = useLocation({ select: (location) => location.pathname });
  // Only the console can say anything, and it needs accounts.
  const on = instance.accounts.methods.length > 0;
  const [told, setTold] = useState<Told>();
  const [now, setNow] = useState(() => Date.now());
  const [hidden, setHidden] = useState(() => localStorage.getItem(HIDDEN));
  const heard = useRef(new Set<string>());

  useEffect(() => {
    if (!on) return;
    let live = true;
    const look = () => {
      if (document.visibilityState === "hidden") return;
      void ask().then((next) => {
        if (!live) return;
        setNow(Date.now());
        if (next) setTold(next);
      });
    };
    look();
    const timer = setInterval(look, EVERY);
    document.addEventListener("visibilitychange", look);
    return () => {
      live = false;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, [on, here]);

  const due = told?.restart?.at;
  useEffect(() => {
    if (due === undefined) return;
    const timer = setInterval(() => setNow(Date.now()), 5000);
    return () => clearInterval(timer);
  }, [due]);

  const announcement = told?.announcement?.id === hidden ? null : told?.announcement;
  const restart = told?.restart && now < told.restart.at + GIVEN_UP ? told.restart : null;
  const minutes = restart ? Math.ceil((restart.at - now) / 60_000) : 0;
  const warning = !restart
    ? undefined
    : minutes < 1
      ? t("notices.restarting", { name: instance.identity.name })
      : minutes === 1
        ? t("notices.restartSoon", { name: instance.identity.name })
        : t("notices.restartIn", { name: instance.identity.name, count: minutes });

  // A screen reader hears each announcement once, and of a restart at first and then near the end.
  const stage = minutes < 1 ? "now" : minutes === 1 ? "soon" : minutes <= 5 ? "near" : "planned";
  const announced = announcement ? { key: announcement.id, words: announcement.words } : undefined;
  const warned = restart && warning ? { key: `${restart.id} ${stage}`, words: warning } : undefined;
  useEffect(() => {
    const fresh = [warned, announced].filter((one) => one && !heard.current.has(one.key));
    if (fresh.length === 0) return;
    for (const one of fresh) if (one) heard.current.add(one.key);
    // Together, because a second one said at once replaces the first.
    say(fresh.map((one) => one?.words).join(" "));
  });

  if (!warning && !announcement) return null;
  return (
    <section aria-label={t("notices.label")}>
      {warning ? (
        <div className="shell__update hf-paper">
          <p>{warning}</p>
        </div>
      ) : null}
      {announcement ? (
        <div className="shell__update hf-paper">
          <p>{announcement.words}</p>
          <Button
            aria-label={t("notices.hideLabel")}
            onClick={() => {
              localStorage.setItem(HIDDEN, announcement.id);
              setHidden(announcement.id);
              // The button they pressed is gone.
              document.getElementById("main")?.focus();
            }}
          >
            {t("notices.hide")}
          </Button>
        </div>
      ) : null}
    </section>
  );
}
