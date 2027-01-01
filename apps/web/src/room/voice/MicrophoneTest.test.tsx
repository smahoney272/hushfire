import { axeViolations } from "@hushfire/ui/testing";
import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import { loudness, MicrophoneTest } from "./MicrophoneTest";

let volume = 0;
const stopped = vi.fn();
const closed = vi.fn(() => Promise.resolve());
const getUserMedia = vi.fn();

class Sound {
  createAnalyser = () => ({
    fftSize: 4,
    getFloatTimeDomainData: (into: Float32Array) => into.fill(volume),
  });
  createMediaStreamSource = () => ({ connect: vi.fn() });
  close = closed;
}

beforeEach(() => {
  volume = 0;
  vi.clearAllMocks();
  getUserMedia.mockResolvedValue({ getTracks: () => [{ stop: stopped }] });
  vi.stubGlobal("AudioContext", Sound);
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia },
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, "mediaDevices");
});

it("measures how loud a sound is", () => {
  expect(loudness(new Float32Array())).toBe(0);
  expect(loudness(new Float32Array([0.5, -0.5, 0.5, -0.5]))).toBeCloseTo(0.5);
});

it("shows that the microphone hears them, and lets go of it after", async () => {
  const { container, unmount } = renderInApp(<MicrophoneTest />);
  expect(getUserMedia).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "Test my microphone" }));
  expect(await screen.findByText(/Say something/)).toBeInTheDocument();
  expect(screen.getByRole("meter", { name: "How loud you are" })).toBeInTheDocument();
  volume = 0.2;
  await waitFor(() =>
    expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent("It hears you"),
  );
  // It stays said once it's been heard.
  volume = 0;
  await act(() => new Promise((done) => setTimeout(done, 150)));
  expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent("It hears you");
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Stop the test" }));
  expect(stopped).toHaveBeenCalledOnce();
  expect(closed).toHaveBeenCalledOnce();

  await userEvent.click(screen.getByRole("button", { name: "Test my microphone" }));
  await screen.findByRole("meter");
  unmount();
  expect(stopped).toHaveBeenCalledTimes(2);
});

it("says so when it can't use the microphone", async () => {
  getUserMedia.mockRejectedValue(new Error("no"));
  renderInApp(<MicrophoneTest />);
  await userEvent.click(screen.getByRole("button", { name: "Test my microphone" }));
  await waitFor(() =>
    expect(within(screen.getByRole("main")).getByRole("status")).not.toBeEmptyDOMElement(),
  );
  expect(screen.getByRole("button", { name: "Test my microphone" })).toBeInTheDocument();
});
