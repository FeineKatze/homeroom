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
  let from: { x: number; y: number; id: number } | undefined;

  const down = (event: PointerEvent) => {
    // A second finger does not start another swipe.
    if (event.isPrimary) from = { x: event.clientX, y: event.clientY, id: event.pointerId };
  };
  const up = (event: PointerEvent) => {
    if (!from || event.pointerId !== from.id) return;
    const way = swipeDirection(event.clientX - from.x, event.clientY - from.y);
    from = undefined;
    const handler = way && current?.[way];
    if (!handler) return;
    handler();
    const stop = (click: Event) => click.stopPropagation();
    node.addEventListener("click", stop, { capture: true, once: true });
    setTimeout(() => node.removeEventListener("click", stop, { capture: true }), 100);
  };
  const cancel = (event: PointerEvent) => {
    if (event.pointerId === from?.id) from = undefined;
  };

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

export interface Drag {
  /** While a finger is moved sideways: how far from where it went down. */
  move: (dx: number) => void;
  /** Once it is lifted: how far, and how fast in pixels a millisecond. */
  end: (dx: number, speed: number) => void;
}

/** Follows a finger moved sideways, for a Svelte `use:drag`. Up and down is not
    its business: whoever is told to scroll or to swipe can have that. */
export function drag(node: HTMLElement, handlers?: Drag) {
  let current = handlers;
  let from: { x: number; y: number; at: number; id: number } | undefined;
  let moving = false;

  const down = (event: PointerEvent) => {
    // A second finger, pressed or lifted while the first is dragging, changes nothing.
    if (!event.isPrimary) return;
    from = { x: event.clientX, y: event.clientY, at: event.timeStamp, id: event.pointerId };
    moving = false;
  };
  const move = (event: PointerEvent) => {
    if (!from || event.pointerId !== from.id) return;
    const [dx, dy] = [event.clientX - from.x, event.clientY - from.y];
    if (!moving) {
      if (Math.abs(dy) > 12 && Math.abs(dy) >= Math.abs(dx)) from = undefined;
      else if (Math.abs(dx) > 12) {
        moving = true;
        // Keeps the movements coming when the finger leaves the element.
        try {
          node.setPointerCapture?.(event.pointerId);
        } catch {
          // A pointer that is already gone: nothing to keep.
        }
      }
      if (!moving) return;
    }
    current?.move(dx);
  };
  const up = (event: PointerEvent) => {
    if (!from || event.pointerId !== from.id) return;
    const [dx, ms] = [event.clientX - from.x, Math.max(1, event.timeStamp - from.at)];
    const was = moving;
    from = undefined;
    moving = false;
    if (!was) return;
    current?.end(dx, dx / ms);
    const stop = (click: Event) => click.stopPropagation();
    node.addEventListener("click", stop, { capture: true, once: true });
    setTimeout(() => node.removeEventListener("click", stop, { capture: true }), 100);
  };
  const cancel = (event: PointerEvent) => {
    if (event.pointerId !== from?.id) return;
    if (moving) current?.end(0, 0);
    from = undefined;
    moving = false;
  };

  node.addEventListener("pointerdown", down);
  node.addEventListener("pointermove", move);
  node.addEventListener("pointerup", up);
  node.addEventListener("pointercancel", cancel);
  return {
    update(next?: Drag) {
      current = next;
    },
    destroy() {
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", up);
      node.removeEventListener("pointercancel", cancel);
    },
  };
}
