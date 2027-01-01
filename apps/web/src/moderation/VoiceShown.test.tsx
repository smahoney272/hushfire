import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { renderInApp } from "../test/render";
import { CaptionsShown, VoiceShown } from "./VoiceShown";

it("says who talked, for how long, and what was private", async () => {
  const at = 1_798_000_000;
  const voice = [
    { person: 1, name: "Ana", from: at, to: at + 12, private: false },
    { person: 4, from: at + 20, to: at + 20, private: true },
  ];
  const { container } = renderInApp(<VoiceShown voice={voice} />);
  const [ana, left] = screen.getAllByRole("listitem");
  expect(ana).toHaveTextContent(/^Ana talked at .*, for 12 seconds$/);
  expect(left).toHaveTextContent(
    /^Someone who has left talked at .*, for a second \(in private\)$/,
  );
  expect(await axeViolations(container)).toEqual([]);
});

it("shows captions the reporter chose to, and which were in private", async () => {
  const at = 1_798_000_000;
  const captions = [
    { person: 1, name: "Ana", at, words: "Hello", private: false },
    { person: 4, at, words: "Psst", private: true },
  ];
  const { container } = renderInApp(<CaptionsShown captions={captions} />);
  const [ana, left] = screen.getAllByRole("listitem");
  expect(ana).toHaveTextContent(/^Ana .*: Hello$/);
  expect(left).toHaveTextContent(/^Someone who has left .* \(in private\): Psst$/);
  expect(await axeViolations(container)).toEqual([]);
});
