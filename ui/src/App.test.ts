// Smoke test: the page renders what the mock backend says.

import { render, screen } from "@testing-library/svelte";
import { expect, test } from "vitest";

import App from "./App.svelte";

test("shows the placeholder with the mock backend", async () => {
  render(App);
  expect(await screen.findByText(/mock backend: Study PC, \d+ open tasks/)).toBeTruthy();
});
