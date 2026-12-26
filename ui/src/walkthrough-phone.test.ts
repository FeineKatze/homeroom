// The phone steps of scripts/phone-test/ against the stand-in backend, in the
// phone layout: this shows that they find what they look for. Notifications and
// closing the app need a phone.

import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { afterEach, test, vi } from "vitest";

vi.mock("./platform/back", () => ({ onBack: vi.fn(() => () => {}) }));

import { controls } from "./api/mock";
import App from "./App.svelte";
import { layout } from "./layout.svelte";
// @ts-expect-error -- a plain script, without types
import { phoneSteps } from "../../scripts/phone-test/steps.mjs";
// @ts-expect-error -- the same
import { inPage } from "../../scripts/ui-test/page.mjs";
// @ts-expect-error -- the same
import { ui } from "../../scripts/ui-test/steps.mjs";

afterEach(() => {
  cleanup();
  controls.reset();
  localStorage.clear();
  layout.phone = false;
});

const driver = {
  run: async (op: string, ...args: unknown[]) => inPage(op, ...args),
  async click(el: HTMLElement) {
    if (document.activeElement !== el) (document.activeElement as HTMLElement | null)?.blur();
    el.focus();
    await fireEvent.click(el);
  },
  async type(el: HTMLInputElement, text: string, clear: boolean) {
    el.focus();
    await fireEvent.input(el, { target: { value: clear ? text : el.value + text } });
    if (el.tagName === "INPUT") await fireEvent.change(el);
  },
};

const phone = {
  settle: 1000,
  note() {},
  now: async () => Date.now(),
  // Android's button is not here: the arrow that does the same.
  async back() {
    const spec = { css: "button", name: "Back" };
    const found = await ui(driver).find(spec);
    await driver.click(found);
  },
  async notified() {},
  async planned() {},
  clock: async () => Date.now(),
  // Not done here: each of these is where a scenario stops.
  cleanUp: async () => {},
  alarms: async () => 0,
};

type Step = { id: string; name: string; real?: boolean; androidOnly?: boolean; run: (...args: unknown[]) => Promise<void> };

test.each((phoneSteps as Step[]).filter((s) => !s.real))(
  "walkthrough $id: $name",
  async ({ run }) => {
    layout.phone = true;
    render(App);
    await run(ui(driver), phone);
  },
  60_000,
);

// Those that need a phone: only as far as the first thing only a phone can do.
test.each((phoneSteps as Step[]).filter((s) => s.real && !s.androidOnly))(
  "walkthrough $id gets as far as the phone is needed",
  async ({ run }) => {
    layout.phone = true;
    render(App);
    const stop = new Error("this is where the app is closed");
    await run(ui(driver), {
      ...phone,
      home: async () => Promise.reject(stop),
      forceStop: async () => Promise.reject(stop),
      // 28 pairs first; 27 switches background sync, which only Android has.
      pc: { pair: async () => Promise.reject(stop) },
    }).catch((e: Error) => {
      if (e !== stop) throw e;
    });
  },
  60_000,
);
