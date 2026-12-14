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

async function devices() {
  controls.latency(0);
  render(App);
  await fireEvent.click(await screen.findByRole("tab", { name: "Devices" }));
  return within(screen.getByRole("tabpanel", { name: "Devices" }));
}

test("this device can be renamed", async () => {
  const pane = await devices();
  await fireEvent.click(pane.getByRole("button", { name: "Rename" }));
  await fireEvent.input(pane.getByRole("textbox", { name: "Device name" }), { target: { value: "Desk" } });
  await fireEvent.click(pane.getByRole("button", { name: "Save" }));
  expect(await pane.findByText("Desk")).toBeTruthy();
});

test("a shown code goes away once it is used", async () => {
  const pane = await devices();
  await fireEvent.click(pane.getByRole("button", { name: "Pair: show code" }));
  await pane.findByRole("textbox", { name: "Pairing code" });
  controls.pairingUsed();
  await waitFor(() => expect(pane.queryByRole("textbox", { name: "Pairing code" })).toBeNull());
  expect(pane.getByRole("status").textContent).toBe("Paired.");
});

test("a code that reaches nobody says what to check", async () => {
  const pane = await devices();
  await fireEvent.click(pane.getByRole("button", { name: "Pair: enter code" }));
  await fireEvent.input(pane.getByRole("textbox", { name: "Pairing code" }), {
    target: { value: "SS1OFFLINE" },
  });
  await fireEvent.click(pane.getByRole("button", { name: "Pair" }));
  expect((await pane.findByRole("status")).textContent).toContain("same network");
});

test("revoking takes two clicks", async () => {
  const pane = await devices();
  const revoked = () => pane.queryAllByText("revoked").length;
  const before = revoked();
  await fireEvent.click(pane.getAllByRole("button", { name: "Revoke", hidden: true })[0]!);
  expect(revoked()).toBe(before);
  await fireEvent.click(pane.getByRole("button", { name: /Click again: permanent/, hidden: true }));
  await waitFor(() => expect(revoked()).toBe(before + 1));
});
