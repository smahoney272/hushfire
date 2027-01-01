import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { Cover, Streaming, useCover } from "./Cover";
import { LinkToShare } from "./LinkToShare";

function Secret({ until }: { until: string }) {
  return (
    <Cover what="your secret" cover={useCover(until)}>
      <p>tapioca</p>
    </Cover>
  );
}

const inApp = (streaming: boolean, until = "night 1") => (
  <Streaming.Provider value={streaming}>
    <Secret until={until} />
  </Streaming.Provider>
);

describe("a cover over something private", () => {
  it("isn't there unless other people can see the screen", () => {
    renderInApp(inApp(false));
    expect(screen.getByText("tapioca")).toBeVisible();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("takes it off the page until it's asked for, and again when things move on", async () => {
    const { container, rerender } = renderInApp(inApp(true));
    expect(container).not.toHaveTextContent("tapioca");
    expect(await axeViolations(container)).toEqual([]);

    const button = screen.getByRole("button", { name: "Show your secret" });
    await userEvent.click(button);
    expect(screen.getByText("tapioca")).toBeVisible();
    expect(button).toHaveFocus();
    expect(button).toHaveAccessibleName("Cover your secret");

    rerender(inApp(true, "day 2"));
    expect(container).not.toHaveTextContent("tapioca");
  });

  it("leaves a link that can be copied without being shown", async () => {
    const user = userEvent.setup();
    const copy = vi.spyOn(navigator.clipboard, "writeText");
    const url = "https://play.example/online/tapioca";
    const { container } = renderInApp(
      <Streaming.Provider value>
        <LinkToShare url={url} label="Invite link" help="Send it only to the people playing." />
      </Streaming.Provider>,
    );
    expect(container.innerHTML).not.toContain("tapioca");
    await user.click(screen.getByRole("button", { name: "Copy the link" }));
    expect(copy).toHaveBeenCalledWith(url);

    copy.mockRejectedValue(new Error("not allowed"));
    await user.click(screen.getByRole("button", { name: "Link copied" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Your browser didn't let us copy it.");
    expect(container.innerHTML).not.toContain("tapioca");
    await user.click(screen.getByRole("button", { name: "Show Invite link" }));
    expect(screen.getByLabelText("Invite link")).toHaveValue(url);
  });
});
