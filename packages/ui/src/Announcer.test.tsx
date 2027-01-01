import { act, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { AnnouncerProvider, useAnnounce } from "./Announcer";

function Probe({ onReady }: { onReady: (announce: (m: string) => void) => void }) {
  onReady(useAnnounce());
  return null;
}

describe("Announcer", () => {
  it("speaks through a polite status region", () => {
    let announce: (m: string) => void = () => {};
    render(
      <AnnouncerProvider>
        <Probe onReady={(a) => (announce = a)} />
      </AnnouncerProvider>,
    );
    act(() => announce("Night 2 falls. You have a night action."));
    expect(screen.getByRole("status")).toHaveTextContent("Night 2 falls. You have a night action.");
    expect(screen.getByRole("status")).toHaveAttribute("aria-live", "polite");
  });

  it("refuses to run without a provider", () => {
    expect(() => render(<Probe onReady={() => {}} />)).toThrow(/AnnouncerProvider/);
  });
});
