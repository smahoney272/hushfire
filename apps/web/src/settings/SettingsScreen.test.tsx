import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockMedia, renderAt } from "../test/render";

const root = document.documentElement;

describe("the settings screen", () => {
  it("follows the device until the player chooses", async () => {
    const media = mockMedia(["(prefers-color-scheme: dark)"]);
    await renderAt("/settings");
    await waitFor(() => expect(root.dataset.theme).toBe("night"));
    media.set([]);
    await waitFor(() => expect(root.dataset.theme).toBe("day"));

    await userEvent.click(screen.getByRole("radio", { name: "Night" }));
    expect(root.dataset.theme).toBe("night");
    media.set(["(prefers-color-scheme: dark)"]);
    media.set([]);
    expect(root.dataset.theme).toBe("night");
  });

  it("turns motion down for reduced-motion users, and off on request", async () => {
    mockMedia(["(prefers-reduced-motion: reduce)"]);
    await renderAt("/settings");
    await waitFor(() => expect(root.dataset.motion).toBe("calm"));
    await userEvent.click(screen.getByRole("radio", { name: "Off: no animation" }));
    expect(root.dataset.motion).toBe("off");
    expect(screen.getByRole("status")).toHaveTextContent("Saved.");
  });

  it("remembers choices on this device", async () => {
    const first = await renderAt("/settings");
    await userEvent.click(screen.getByRole("radio", { name: "Same readable font as the text" }));
    expect(root.dataset.font).toBe("readable");
    first.unmount();
    await renderAt("/settings");
    expect(screen.getByRole("radio", { name: "Same readable font as the text" })).toBeChecked();
  });

  it("groups each choice under its name", async () => {
    await renderAt("/settings");
    expect(screen.getByRole("group", { name: "Theme" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Motion" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Headings" })).toBeInTheDocument();
    const votes = screen.getByRole("group", { name: "What a screen reader reads out in votes" });
    expect(within(votes).getByRole("radio", { checked: true })).toHaveAccessibleName(
      "Key moments and a running count",
    );
  });
});
