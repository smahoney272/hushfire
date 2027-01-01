import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { renderAt } from "../test/render";

describe("the app shell", () => {
  it("names the instance from config, not from code", async () => {
    await renderAt("/");
    expect(screen.getByRole("link", { name: "Hushfire home" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1, name: "Pull up a chair" })).toBeInTheDocument();
    await waitFor(() => expect(document.title).toBe("Home · Hushfire"));
  });

  it("offers a skip link first, pointing at the main region", async () => {
    await renderAt("/");
    await userEvent.tab();
    const skip = screen.getByRole("link", { name: "Skip to main content" });
    expect(skip).toHaveFocus();
    expect(skip).toHaveAttribute("href", "#main");
    expect(screen.getByRole("main")).toHaveAttribute("id", "main");
  });

  it("marks the current page in the navigation", async () => {
    await renderAt("/settings");
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(within(nav).getByRole("link", { name: "Settings" })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("moves focus to the new page's heading and announces it", async () => {
    await renderAt("/");
    await userEvent.click(screen.getByRole("link", { name: "See a sample table" }));
    const heading = await screen.findByRole("heading", { level: 1, name: "Sample table" });
    await waitFor(() => expect(heading).toHaveFocus());
    expect(screen.getByRole("status")).toHaveTextContent("Sample table");
  });

  it("links the source code and shows the optional attribution", async () => {
    await renderAt("/");
    const footer = screen.getByRole("contentinfo");
    expect(within(footer).getByRole("link", { name: "Source code" })).toHaveAttribute(
      "href",
      "https://github.com/smahoney272/hushfire",
    );
    expect(within(footer).getByText("Powered by Hushfire")).toBeInTheDocument();
  });

  it.each(["/", "/table/sample", "/settings"])("has no axe violations at %s", async (path) => {
    const { container } = await renderAt(path);
    await screen.findByRole("heading", { level: 1 });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("covers private pages, and says so, while other people can see the screen", async () => {
    localStorage.setItem("hushfire.settings.v1", JSON.stringify({ streaming: "on" }));
    const { container } = await renderAt("/account");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("This page is private");
    expect(screen.getByText(/What's private is covered on this screen/)).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Show this page" }));
    expect(screen.queryByText("This page is private")).toBeNull();

    await userEvent.click(screen.getByRole("link", { name: "Home" }));
    expect(await screen.findByRole("heading", { name: "Pull up a chair" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Show this page" })).toBeNull();
  });
});
