// The scripted walkthrough of scripts/ui-test/, against the stand-in backend:
// this keeps it in step with the UI. On the real app: scripts/ui-test.sh.

import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { afterEach, test, vi } from "vitest";

vi.mock("./platform/back", () => ({ onBack: vi.fn(() => () => {}) }));

import { controls } from "./api/mock";
import App from "./App.svelte";
// @ts-expect-error -- a plain script, without types
import { inPage } from "../../scripts/ui-test/page.mjs";
// @ts-expect-error -- the same
import { steps, ui } from "../../scripts/ui-test/steps.mjs";

afterEach(() => {
  cleanup();
  controls.reset();
  localStorage.clear();
});

const driver = {
  run: async (op: string, ...args: unknown[]) => inPage(op, ...args),
  async click(el: HTMLElement) {
    // As a mouse does: the field that had the focus loses it first.
    if (document.activeElement !== el) (document.activeElement as HTMLElement | null)?.blur();
    el.focus();
    await fireEvent.click(el);
  },
  async type(el: HTMLInputElement, text: string, clear: boolean) {
    el.focus();
    await fireEvent.input(el, { target: { value: clear ? text : el.value + text } });
    await fireEvent.change(el);
  },
  async resize() {},
  async screenshot() {},
  press: async (el: HTMLElement, key: string) => void (await fireEvent.keyDown(el, { key })),
  async restart() {
    cleanup();
    render(App);
  },
};

test.each(steps as { id: string; name: string; run: (u: unknown, d: unknown) => Promise<void> }[])(
  "walkthrough $id: $name",
  async ({ run }) => {
    render(App);
    await run(ui(driver), driver);
  },
  30_000,
);
