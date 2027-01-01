import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { SendOut } from "./SendOut";

describe("sending someone out during a game", () => {
  const from = [
    { to: { seat: 2 }, name: "Cai" },
    { to: { person: 7 }, name: "Fay" },
  ];

  it("names who goes before they do", async () => {
    const user = userEvent.setup();
    const onSendOut = vi.fn();
    const { container } = renderInApp(<SendOut from={from} onSendOut={onSendOut} />);
    expect(screen.queryByRole("button")).toBeNull();
    await user.selectOptions(
      screen.getByRole("combobox", { name: "Someone to send out of the room" }),
      "Cai",
    );
    await user.click(screen.getByRole("button", { name: "Send Cai out" }));
    expect(onSendOut).toHaveBeenCalledExactlyOnceWith({ seat: 2 });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("isn't there with nobody to send out", () => {
    renderInApp(<SendOut from={[]} onSendOut={vi.fn()} />);
    expect(screen.queryByRole("heading")).toBeNull();
  });
});
