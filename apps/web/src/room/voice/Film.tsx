import { useEffect, useRef } from "react";
import type { Picture } from "./line";

interface FilmProps {
  /** What this person's own camera sees, if it's theirs. */
  own?: MediaStream | undefined;
  picture?: Picture | undefined;
}

/** What a camera sees. It plays for as long as it's on the page. */
export function Film({ own, picture }: FilmProps) {
  const video = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const element = video.current;
    if (!element) return;
    if (picture) return picture.play(element);
    if (!own) return;
    element.srcObject = own;
    return () => {
      element.srcObject = null;
    };
  }, [own, picture]);
  // Whoever it shows is named beside it, and there's no sound in it.
  return (
    <video
      ref={video}
      autoPlay
      muted
      playsInline
      aria-hidden="true"
      className={own ? "voice__mirror" : undefined}
    />
  );
}
