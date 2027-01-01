import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { Statement } from "../moderation/generated/protocol";
import { renderInApp } from "../test/render";
import { Warnings } from "./Warnings";

const warning: Statement = {
  action: "w1",
  kind: "warning",
  in_room: true,
  place: null,
  rule: "abuse",
  reason: "Please stop shouting at Cai.",
  called: null,
  flagged: false,
  automatic: false,
  given: 1_700_000_000,
  ends: null,
  lifted: null,
  appeal_by: 1_715_000_000,
  can_appeal: true,
  appeals: [],
};

it("shows a warning whole, with a way to appeal, until it's read", async () => {
  const onRead = vi.fn();
  const { container } = renderInApp(
    <Warnings warnings={[warning]} onRead={onRead} rename={vi.fn()} onRenamed={vi.fn()} />,
  );
  expect(screen.getByRole("heading", { name: "A message from a moderator" })).toBeVisible();
  expect(screen.getByText("Please stop shouting at Cai.")).toBeVisible();
  expect(screen.getByText(/Which rule: Abuse/)).toBeVisible();
  expect(await screen.findByText(/A moderator has sent you a warning/)).toBeInTheDocument();
  expect(screen.getByRole("link", { name: /appeal/ })).toHaveAttribute("href", "/decision/w1");
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "I've read this" }));
  expect(onRead).toHaveBeenCalledExactlyOnceWith("w1");
});

it("has someone choose another name, and says why one can't be used", async () => {
  const told = { ...warning, kind: "force-rename" as const, called: "Cai" };
  const onRenamed = vi.fn();
  const rename = vi
    .fn()
    .mockResolvedValueOnce({ refused: "name-changed" })
    .mockResolvedValueOnce({ joined: null });
  const { container } = renderInApp(
    <Warnings warnings={[told]} onRead={vi.fn()} rename={rename} onRenamed={onRenamed} />,
  );
  expect(await screen.findByText(/you have to choose another name/)).toBeInTheDocument();
  expect(screen.getByText("The name: Cai")).toBeVisible();
  expect(screen.queryByRole("button", { name: "I've read this" })).toBeNull();
  const name = screen.getByLabelText("Your name");
  await userEvent.type(name, "Cai");
  await userEvent.click(screen.getByRole("button", { name: "Use this name" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("had you change that name");
  expect(name).toBeInvalid();
  expect(name).toHaveAccessibleDescription(/had you change that name/);
  // A moderator decided that, so an appeal is the way to have it looked at again.
  expect(screen.queryByText("Ask a moderator to allow it")).toBeNull();
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.clear(name);
  await userEvent.type(name, "Kit");
  await userEvent.click(screen.getByRole("button", { name: "Use this name" }));
  expect(onRenamed).toHaveBeenCalledExactlyOnceWith("Kit");
});
