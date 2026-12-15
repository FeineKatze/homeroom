import { expect, test } from "vitest";

import { drag, swipeDirection } from "./swipe";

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


function pointer(node: HTMLElement, type: string, x: number, y: number, at: number) {
  const event = new Event(type, { bubbles: true });
  Object.assign(event, { clientX: x, clientY: y, isPrimary: true, pointerId: 1 });
  Object.defineProperty(event, "timeStamp", { value: at });
  node.dispatchEvent(event);
}

test("a sideways drag reports how far it went, and how fast when let go", () => {
  const node = document.createElement("div");
  const seen: string[] = [];
  const { destroy } = drag(node, {
    move: (dx) => seen.push(`move ${dx}`),
    end: (dx, speed) => seen.push(`end ${dx} ${speed > 0}`),
  });
  pointer(node, "pointerdown", 100, 100, 0);
  pointer(node, "pointermove", 105, 101, 10); // Too little to count yet.
  pointer(node, "pointermove", 140, 104, 20);
  pointer(node, "pointerup", 160, 104, 40);
  expect(seen).toEqual(["move 40", "end 60 true"]);
  destroy();
});

test("a drag that goes up or down is left to others", () => {
  const node = document.createElement("div");
  const seen: string[] = [];
  drag(node, { move: () => seen.push("move"), end: () => seen.push("end") });
  pointer(node, "pointerdown", 100, 100, 0);
  pointer(node, "pointermove", 104, 150, 10);
  pointer(node, "pointermove", 150, 160, 20);
  pointer(node, "pointerup", 150, 160, 30);
  expect(seen).toEqual([]);
});
