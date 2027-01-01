import { useCallback, useState } from "react";
import type { PersonId } from "../generated/protocol";

/** A key held to talk: which one it is on the keyboard, and what's written on it. */
export interface HeldKey {
  code: string;
  label: string;
}

/** What someone has chosen about voice on this device. */
export interface VoiceChoices {
  /** Whether they're heard only while they hold a button or a key. */
  hold: boolean;
  key?: HeldKey | undefined;
  /** How loud the table is while they talk in private, from 0 to 1. */
  behind: number;
  /** Whether cameras are shown in people's seats, once they've said. Until then it's so unless they have less move. */
  seats?: boolean | undefined;
  /** Whether what's behind them is blurred while their camera is on. */
  blur?: boolean | undefined;
  /** Whether they come in without a microphone, such as to sign or only to listen. */
  silent?: boolean | undefined;
  /** Whether this device makes captions of what they say. */
  captions?: boolean | undefined;
  /** Whether they read captions of what others say, and whether those are large. */
  reads?: boolean | undefined;
  large?: boolean | undefined;
}

/** How they've set the others in one room, for themselves alone. */
export interface Levels {
  /** How loud each is, from 0 to 2, where it isn't 1. */
  volumes: Partial<Record<PersonId, number>>;
  /** Whom they've muted. */
  muted: PersonId[];
  /** Whose cameras they've hidden. */
  hidden: PersonId[];
}

export const usual: VoiceChoices = { hold: false, behind: 0.2 };

const people = (value: unknown): PersonId[] =>
  Array.isArray(value) ? value.filter((id) => typeof id === "number") : [];

/** The loudest someone can be made, for a quiet microphone. */
export const LOUDEST = 2;

const choicesKey = "hushfire.voice.v1";
const levelsKey = (room: string) => `hushfire.voice.${room}.v1`;

/** How loud someone is for this person. */
export const volumeOf = ({ volumes, muted }: Levels, person: PersonId) =>
  muted.includes(person) ? 0 : (volumes[person] ?? 1);

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null;
const within = (value: unknown, most: number): value is number =>
  typeof value === "number" && value >= 0 && value <= most;

function read(store: Storage, key: string): Record<string, unknown> {
  try {
    const kept: unknown = JSON.parse(store.getItem(key) ?? "{}");
    return isObject(kept) ? kept : {};
  } catch {
    return {};
  }
}

/** What was chosen before, leaving out whatever makes no sense. */
export function loadChoices(): VoiceChoices {
  const { hold, key, behind, seats, blur, silent, ...kept } = read(localStorage, choicesKey);
  return {
    hold: hold === true,
    behind: within(behind, 1) ? behind : usual.behind,
    ...(typeof seats === "boolean" ? { seats } : {}),
    ...(blur === true ? { blur } : {}),
    ...(silent === true ? { silent } : {}),
    ...(kept.captions === true ? { captions: true } : {}),
    ...(kept.reads === true ? { reads: true } : {}),
    ...(kept.large === true ? { large: true } : {}),
    ...(isObject(key) && typeof key.code === "string" && typeof key.label === "string"
      ? { key: { code: key.code, label: key.label } }
      : {}),
  };
}

export function loadLevels(room: string): Levels {
  const { volumes, muted, hidden } = read(sessionStorage, levelsKey(room));
  const kept: Levels["volumes"] = {};
  for (const [id, volume] of Object.entries(isObject(volumes) ? volumes : {})) {
    if (within(volume, LOUDEST)) kept[Number(id)] = volume;
  }
  return { volumes: kept, muted: people(muted), hidden: people(hidden) };
}

/** What someone has chosen about voice, kept on this device, and how loud each person in a room is, kept until the tab closes. */
export function useVoiceChoices(room: string) {
  const [choices, setChoices] = useState(loadChoices);
  const [levels, setLevels] = useState(() => loadLevels(room));
  return {
    choices,
    levels,
    choose: useCallback(
      (change: Partial<VoiceChoices>) => {
        const now = { ...choices, ...change };
        localStorage.setItem(choicesKey, JSON.stringify(now));
        setChoices(now);
      },
      [choices],
    ),
    setLevels: useCallback(
      (now: Levels) => {
        sessionStorage.setItem(levelsKey(room), JSON.stringify(now));
        setLevels(now);
      },
      [room],
    ),
  };
}
