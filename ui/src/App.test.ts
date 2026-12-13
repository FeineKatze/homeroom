// The frame, against the mock backend.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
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

const list = (name: string) => within(screen.getByRole("region", { name }));

test("tasks and events are listed apart, and a task can be ticked off", async () => {
  render(App);
  await screen.findByText("Sign the excursion form");
  expect(list("Tasks").queryByText("Maths · room 204")).toBeNull();
  expect(list("Events").getAllByText("Maths · room 204").length).toBeGreaterThan(1);

  const box = () => list("Tasks").getByRole("checkbox", { name: "Done: Sign the excursion form" });
  await fireEvent.click(box());
  await waitFor(() => expect((box() as HTMLInputElement).checked).toBe(true));
});

test("a date can be skipped, and a whole series takes two clicks to delete", async () => {
  render(App);
  await screen.findByRole("region", { name: "Events" });
  const rows = () => list("Events").queryAllByText("Maths · room 204").length;
  await waitFor(() => expect(rows()).toBeGreaterThan(1));
  const before = rows();
  const row = () => within(list("Events").getAllByText("Maths · room 204")[0]!.closest("li")!);

  await fireEvent.click(row().getByRole("button", { name: "skip" }));
  await waitFor(() => expect(rows()).toBe(before - 1));
  await fireEvent.click(row().getByRole("button", { name: "Delete Maths · room 204" }));
  expect(rows()).toBe(before - 1);
  await fireEvent.click(row().getByRole("button", { name: "Delete Maths · room 204" }));
  await waitFor(() => expect(rows()).toBe(0));
});

test("resting the pointer on something explains it", async () => {
  render(App);
  await screen.findByRole("tab", { name: "Manage" });
  await fireEvent.pointerEnter(tab("Calendar"));
  expect((await screen.findByRole("tooltip")).textContent).toBe("Month view of tasks and events");
  await fireEvent.pointerLeave(tab("Calendar"));
  expect(screen.queryByRole("tooltip")).toBeNull();
});
