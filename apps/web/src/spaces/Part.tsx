import type { ReactNode } from "react";
import { News, type Part as PartName, type SpaceNews } from "./News";

interface PartProps {
  at: PartName;
  title: string;
  news: SpaceNews | undefined;
  children: ReactNode;
}

/** A part of the page for a space or a group, with what became of the last change made in it. */
export function Part({ at, title, news, children }: PartProps) {
  const id = `space-${at}`;
  return (
    <section className="spaces__part" aria-labelledby={id}>
      <h2 id={id} tabIndex={-1} className="hf-heading">
        {title}
      </h2>
      <News at={at} news={news} />
      {children}
    </section>
  );
}
