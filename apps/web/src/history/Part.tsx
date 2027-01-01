import type { ReactNode } from "react";

/** One part of a page of numbers. */
export function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="spaces__part">
      <h2 className="hf-heading">{title}</h2>
      {children}
    </section>
  );
}
