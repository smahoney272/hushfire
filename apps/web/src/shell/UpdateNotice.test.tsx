import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { useState } from "react";
import { beforeEach, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { UpdateNotice } from "./UpdateNotice";

const worker = vi.hoisted(() => ({ ready: false, update: vi.fn(() => Promise.resolve()) }));

vi.mock("virtual:pwa-register/react", () => ({
  useRegisterSW: () => ({
    needRefresh: useState(worker.ready),
    offlineReady: useState(false),
    updateServiceWorker: worker.update,
  }),
}));

beforeEach(() => worker.update.mockClear());

it("says nothing until an update is ready", () => {
  worker.ready = false;
  renderInApp(<UpdateNotice />);
  expect(screen.queryByRole("button")).toBeNull();
});

it("updates only when asked", async () => {
  worker.ready = true;
  renderInApp(<UpdateNotice />);
  expect(screen.getByText(/A new version is ready/, { selector: "p" })).toBeVisible();
  expect(await within(screen.getByRole("status")).findByText(/A new version/)).toBeInTheDocument();
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((v) => v.id)).toEqual([]);
  expect(worker.update).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "Update now" }));
  expect(worker.update).toHaveBeenCalledExactlyOnceWith(true);
  expect(screen.getByText("Updating…", { selector: "p" })).toBeVisible();
});

it("goes away when told later", async () => {
  worker.ready = true;
  renderInApp(<UpdateNotice />);
  await userEvent.click(screen.getByRole("button", { name: "Later" }));
  expect(screen.queryByRole("button")).toBeNull();
  expect(worker.update).not.toHaveBeenCalled();
});
