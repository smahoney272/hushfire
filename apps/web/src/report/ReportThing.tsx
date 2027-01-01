import type { Category } from "./generated/protocol";
import { ReportForm, type Reporting } from "./ReportForm";

const categories: readonly Category[] = [
  "spam",
  "identity-harassment",
  "abuse",
  "threats",
  "child-safety",
  "underage",
  "other",
];

interface ReportThingProps {
  title: string;
  lead: string;
  send: (category: Category, words: string) => Promise<Reporting>;
}

/** Reporting something people here can all see. */
export function ReportThing({ title, lead, send }: ReportThingProps) {
  return (
    <details className="board__more">
      <summary>{title}</summary>
      <p>{lead}</p>
      <ReportForm categories={categories} most={1000} needsWords={false} send={send}>
        {null}
      </ReportForm>
    </details>
  );
}
