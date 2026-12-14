// The arithmetic of the two time selectors.

export const pad = (n: number) => String(n).padStart(2, "0");

/** `value` moved `steps` steps, going around at `size`. From between two
    steps, the first one goes to the next of them. */
export function turn(value: number, steps: number, step: number, size: number): number {
  const on = value % step === 0;
  const from = on ? value / step : steps > 0 ? Math.floor(value / step) : Math.ceil(value / step);
  const count = size / step;
  return (((from + steps) % count) + count) % count * step;
}

/** What a point on the clock face stands for. `x` and `y` are measured from
    its middle, in parts of its radius. */
export function onClock(x: number, y: number, hand: "hour" | "minute", fine: boolean): number {
  const turned = (Math.atan2(x, -y) / (2 * Math.PI) + 1) % 1;
  if (hand === "minute") {
    const minute = Math.round(turned * 60) % 60;
    return fine ? minute : (Math.round(minute / 5) * 5) % 60;
  }
  // The inner ring is the afternoon.
  const hour = Math.round(turned * 12) % 12;
  return Math.hypot(x, y) < INNER_EDGE ? hour + 12 : hour;
}

/** Where the rings of the clock are, in parts of the radius. */
export const OUTER = 0.82;
export const INNER = 0.54;
const INNER_EDGE = (OUTER + INNER) / 2;
