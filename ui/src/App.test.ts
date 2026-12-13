// The frame, against the mock backend.

import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";

import { controls } from "./api/mock";
import App from "./App.svelte";

afterEach(() => {
  cleanup();
  controls.reset();
});

const tab = (name: string) => screen.getByRole("tab", { name });
const chosen = (name: string) => tab(name).getAttribute("aria-selected") === "true";

test("the two panels switch tabs on their own", async () => {
  render(App);
  await screen.findByRole("tab", { name: "Manage" });
  expect(chosen("Manage") && chosen("Tasks/Events")).toBe(true);
  await fireEvent.click(tab("Calendar"));
  await fireEvent.click(tab("Devices"));
  expect(chosen("Calendar") && chosen("Devices")).toBe(true);
  await fireEvent.keyDown(tab("Calendar"), { key: "ArrowRight" });
  expect(chosen("WebUntis") && chosen("Devices")).toBe(true);
});

test("warnings show while something is wrong", async () => {
  render(App);
  await screen.findByRole("tab", { name: "Manage" });
  expect(screen.queryByRole("alert")).toBeNull();
  controls.networkError("port taken");
  expect((await screen.findByRole("alert")).textContent).toContain("Networking is off: port taken");
});

test("only theme files name colors", () => {
  const sources = import.meta.glob<string>(["./**/*.{svelte,css}", "!./styles/themes/**"], {
    query: "?raw",
    import: "default",
    eager: true,
  });
  const colored = Object.entries(sources)
    .filter(([, source]) => /(:|\s)#[0-9a-f]{3,8}\b|\b(rgb|hsl)a?\(/i.test(source))
    .map(([file]) => file);
  expect(Object.keys(sources).length).toBeGreaterThan(5);
  expect(colored).toEqual([]);
});
