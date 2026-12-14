import { expect, test } from "vitest";

import { moveCursor } from "./cursor";

test("the cursor stays with the text it was in", () => {
  // Added behind it, in front of it, and removed in front of it.
  expect(moveCursor("one two", "one two three", 3)).toBe(3);
  expect(moveCursor("one two", "zero one two", 3)).toBe(8);
  expect(moveCursor("zero one two", "one two", 8)).toBe(3);
  // Replaced around it.
  expect(moveCursor("a middle z", "a other z", 5)).toBe(7);
});
