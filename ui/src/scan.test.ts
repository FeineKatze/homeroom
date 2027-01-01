import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { startScan } from "./platform/scan";

let seen: DocumentVisibilityState = "visible";
const show = (state: DocumentVisibilityState) => {
  seen = state;
  document.dispatchEvent(new Event("visibilitychange"));
};

/** A camera that opens when the test says so. */
function camera() {
  const track = { stop: vi.fn() };
  let open!: () => void;
  const opened = new Promise((resolve) => {
    open = () => resolve({ getTracks: () => [track] });
  });
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia: () => opened },
  });
  return { track, open };
}

function scan() {
  const video = document.createElement("video");
  video.play = vi.fn().mockResolvedValue(undefined);
  const on = {
    ready: vi.fn(),
    found: vi.fn(),
    problem: vi.fn(),
    hidden: vi.fn(),
  };
  return { on, stop: startScan(video, on) };
}

beforeEach(() => {
  seen = "visible";
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => seen,
  });
  vi.useFakeTimers();
});
afterEach(() => void vi.useRealTimers());

test("the permission prompt hiding the app does not close the scanner", async () => {
  const { track, open } = camera();
  const { on, stop } = scan();
  show("hidden");
  // The answer can arrive a moment before the app shows again.
  open();
  await vi.advanceTimersByTimeAsync(200);
  show("visible");
  await vi.advanceTimersByTimeAsync(2000);
  expect(on.hidden).not.toHaveBeenCalled();
  expect(on.ready).toHaveBeenCalled();
  expect(track.stop).not.toHaveBeenCalled();
  stop();
});

test("the camera is closed if the app is left before or after it opens", async () => {
  const early = camera();
  const first = scan();
  show("hidden");
  early.open();
  await vi.advanceTimersByTimeAsync(2000);
  expect(early.track.stop).toHaveBeenCalled();
  expect(first.on.hidden).toHaveBeenCalled();

  show("visible");
  const late = camera();
  const second = scan();
  late.open();
  await vi.advanceTimersByTimeAsync(200);
  show("hidden");
  expect(late.track.stop).toHaveBeenCalled();
  expect(second.on.hidden).toHaveBeenCalled();
});
