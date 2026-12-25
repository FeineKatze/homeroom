// The two-copy scenarios of scripts/ui-test/two.mjs, with the one stand-in
// backend as both devices: nothing to sync, but it shows that they find what
// they look for. Pairing and revoking need two real copies.

import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";

vi.mock("./platform/back", () => ({ onBack: vi.fn(() => () => {}) }));

import { controls } from "./api/mock";
import App from "./App.svelte";
// @ts-expect-error -- a plain script, without types
import { inPage } from "../../scripts/ui-test/page.mjs";
// @ts-expect-error -- the same
import { ui } from "../../scripts/ui-test/steps.mjs";
// @ts-expect-error -- the same
import { twoSteps } from "../../scripts/ui-test/two.mjs";

afterEach(() => {
  cleanup();
  controls.reset();
  localStorage.clear();
  open = undefined;
});

/** Whose window is on the screen: there is room for one. */
let open: object | undefined;

function copy() {
  const me = {};
  const show = () => {
    if (open === me) return false;
    cleanup();
    render(App);
    open = me;
    return true;
  };
  return {
    async run(op: string, ...args: unknown[]) {
      // A new window is not ready at once, and elements of the other are gone.
      if (show()) await new Promise((done) => setTimeout(done, 300));
      return inPage(op, ...args);
    },
    async click(el: HTMLElement) {
      if (document.activeElement !== el) (document.activeElement as HTMLElement | null)?.blur();
      el.focus();
      await fireEvent.click(el);
    },
    async type(el: HTMLInputElement, text: string, clear: boolean) {
      el.focus();
      await fireEvent.input(el, { target: { value: clear ? text : el.value + text } });
      await fireEvent.change(el);
    },
    async close() {
      if (open !== me) return;
      cleanup();
      open = undefined;
    },
    async open() {
      show();
    },
    async restart() {},
  };
}

type Step = { id: string; name: string; real?: boolean; merges?: boolean; run: (...args: unknown[]) => Promise<void> };

test.each((twoSteps as Step[]).filter((s) => !s.real))(
  "walkthrough $id: $name",
  async ({ run, merges }) => {
    const done = run(ui(copy()), ui(copy()), async () => {});
    // It gets to the end, and there finds what one backend cannot give.
    if (merges) await expect(done).rejects.toThrow("a change is missing");
    else await done;
  },
  60_000,
);
