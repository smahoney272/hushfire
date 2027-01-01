import type { TFunction } from "i18next";
import type { SafetySettings } from "./generated/protocol";
import { listIn } from "../shared/formats";

export type SettingName = keyof SafetySettings;

/** Every setting. */
const all: Record<SettingName, true> = {
  minimum_age: true,
  audiences: true,
  names: true,
  photos: true,
  teens_only_staff: true,
  minor_links: true,
  minor_paid: true,
  minors_and_adults: true,
  minors_and_strangers: true,
  protective_hold: true,
  minors_suggested: true,
  minor_profiles: true,
  minor_histories: true,
  minors_broadcast: true,
  direct_messages: true,
  friend_requests: true,
  private_voice: true,
  voice_wait: true,
  video: true,
};
/** Their names, in the order they're shown. */
export const settingNames = Object.keys(all) as SettingName[];

type Say = {
  [K in SettingName]: (value: SafetySettings[K], t: TFunction, language: string) => string;
};

const say: Say = {
  minimum_age: (age, t) => t("safety.value.minimum_age", { age }),
  audiences: (audiences, t, language) => {
    const names = audiences.map((audience) => t(`safety.value.audiences.${audience}`));
    const list = listIn(language, names, "or");
    return `${list.charAt(0).toLocaleUpperCase(language)}${list.slice(1)}.`;
  },
  names: (value, t) => t(`safety.value.names.${value}`),
  teens_only_staff: (value, t) => t(`safety.value.teens_only_staff.${value}`),
  photos: (value, t) => t(`safety.value.photos.${value}`),
  minors_and_adults: (value, t) => t(`safety.value.minors_and_adults.${value}`),
  minors_and_strangers: (value, t) => t(`safety.value.minors_and_strangers.${value}`),
  protective_hold: (value, t) => t(`safety.value.protective_hold.${value}`),
  minors_suggested: (value, t) => t(`safety.value.minors_suggested.${value}`),
  minor_profiles: (value, t) => t(`safety.value.minor_profiles.${value}`),
  minor_histories: (value, t) => t(`safety.value.minor_histories.${value}`),
  minor_links: (value, t) => t(`safety.value.minor_links.${value}`),
  minor_paid: (value, t) => t(`safety.value.minor_paid.${value}`),
  minors_broadcast: (value, t) => t(`safety.value.minors_broadcast.${value}`),
  direct_messages: (value, t) => t(`safety.value.direct_messages.${value}`),
  friend_requests: (value, t) => t(`safety.value.friend_requests.${value}`),
  private_voice: (value, t) => t(`safety.value.private_voice.${value}`),
  voice_wait: (count, t) => t("safety.value.voice_wait", { count }),
  video: (value, t) => t(`safety.value.video.${value}`),
};

/** What a setting means, as a sentence. */
export function meaning<K extends SettingName>(
  name: K,
  settings: Pick<SafetySettings, K>,
  t: TFunction,
  language: string,
): string {
  return say[name](settings[name], t, language);
}
