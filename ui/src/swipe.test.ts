import { expect, test } from "vitest";

import { swipeDirection } from "./swipe";

test("swipes go the way they were mostly moved", () => {
  expect(swipeDirection(-80, 5)).toBe("left");
  expect(swipeDirection(80, -10)).toBe("right");
  expect(swipeDirection(4, -90)).toBe("up");
  expect(swipeDirection(-6, 90)).toBe("down");
});

test("a tap, or a slanting movement, is no swipe", () => {
  expect(swipeDirection(10, -12)).toBeUndefined();
  expect(swipeDirection(60, 50)).toBeUndefined();
});
