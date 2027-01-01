import type { SeatId } from "@hushfire/engine";
import { useEffect, type ReactNode } from "react";
import { noFilms, type SeatFilms } from "../../table/seated";
import type { PersonId, Voice } from "../generated/protocol";
import { Film } from "./Film";
import type { OwnVoice } from "./useVoice";

interface SeatFilmsOf {
  voice: Voice;
  /** Who this person is, once the room has said. */
  you: PersonId | undefined;
  own: Pick<OwnVoice, "camera" | "pictures">;
  /** Whose cameras they've hidden. */
  hidden: readonly PersonId[];
  /** Whether they want cameras in people's seats. */
  shown: boolean;
  onFilms: (films: SeatFilms) => void;
}

/** Hands over the cameras this person sees now, to show in people's seats. */
export function useSeatFilms({ voice, you, own, hidden, shown, onFilms }: SeatFilmsOf) {
  const { people, cameras } = voice;
  const { pictures } = own;
  const mine = own.camera.picture;
  useEffect(() => {
    const films = new Map<SeatId, ReactNode>();
    for (const { id, seat } of shown && cameras && !cameras.asleep ? people : []) {
      if (seat === undefined || !cameras?.on.includes(id) || hidden.includes(id)) continue;
      const picture = pictures.find(({ person }) => person === id);
      if (id === you && mine) films.set(seat, <Film own={mine} />);
      else if (picture) films.set(seat, <Film picture={picture} />);
    }
    onFilms(films.size > 0 ? films : noFilms);
  }, [cameras, hidden, mine, onFilms, people, pictures, shown, you]);
  // Gone from voice, or the room talks somewhere else now.
  useEffect(() => () => onFilms(noFilms), [onFilms]);
}
