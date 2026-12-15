// Swipes with a finger, for a Svelte `use:swipe`.

export interface Swipes {
  left?: () => void;
  right?: () => void;
  up?: () => void;
  down?: () => void;
}

/** How far a finger has to move to count as a swipe, in pixels. */
export const MIN_SWIPE = 40;

/** Which way a movement went; nothing for a tap or a movement slanting too much. */
export function swipeDirection(dx: number, dy: number): keyof Swipes | undefined {
  const [ax, ay] = [Math.abs(dx), Math.abs(dy)];
  if (Math.max(ax, ay) < MIN_SWIPE) return;
  if (ax > ay * 1.5) return dx < 0 ? "left" : "right";
  if (ay > ax * 1.5) return dy < 0 ? "up" : "down";
}

/** Calls what is given for the way a pointer went between pressing and
    letting go. After a swipe the click that follows it is not passed on, so
    that the swipe does not also press what it ended on. The element needs
    `touch-action` to say which ways the browser may scroll itself. */
export function swipe(node: HTMLElement, handlers?: Swipes) {
  let current = handlers;
  let from: { x: number; y: number } | undefined;

  const down = (event: PointerEvent) => {
    from = event.isPrimary ? { x: event.clientX, y: event.clientY } : undefined;
  };
  const up = (event: PointerEvent) => {
    if (!from) return;
    const way = swipeDirection(event.clientX - from.x, event.clientY - from.y);
    from = undefined;
    const handler = way && current?.[way];
    if (!handler) return;
    handler();
    const stop = (click: Event) => click.stopPropagation();
    node.addEventListener("click", stop, { capture: true, once: true });
    setTimeout(() => node.removeEventListener("click", stop, { capture: true }), 100);
  };
  const cancel = () => (from = undefined);

  node.addEventListener("pointerdown", down);
  node.addEventListener("pointerup", up);
  node.addEventListener("pointercancel", cancel);
  return {
    update(next?: Swipes) {
      current = next;
    },
    destroy() {
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointerup", up);
      node.removeEventListener("pointercancel", cancel);
    },
  };
}
