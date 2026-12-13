// A short explanation shown while the pointer rests on something:
// `<button use:hint={"Delete"}>`. Drawn by the page, because the web view's own
// `title` tooltips do not appear on every desktop.

const DELAY_MS = 400;
const GAP = 6;

export function hint(node: HTMLElement, text: string) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let box: HTMLElement | undefined;

  function hide() {
    clearTimeout(timer);
    box?.remove();
    box = undefined;
  }

  function show() {
    box = document.createElement("div");
    box.className = "hint";
    box.role = "tooltip";
    box.textContent = text;
    document.body.append(box);
    // Under the element and centered on it, but never outside the window.
    const at = node.getBoundingClientRect();
    const size = box.getBoundingClientRect();
    const left = at.left + (at.width - size.width) / 2;
    const below = at.bottom + GAP;
    const top = below + size.height > window.innerHeight ? at.top - size.height - GAP : below;
    box.style.left = `${Math.max(GAP, Math.min(left, window.innerWidth - size.width - GAP))}px`;
    box.style.top = `${top}px`;
  }

  function enter(event: PointerEvent) {
    // A finger does not hover.
    if (event.pointerType === "touch") return;
    hide();
    timer = setTimeout(show, DELAY_MS);
  }

  const events = ["pointerleave", "pointerdown", "blur"] as const;
  node.addEventListener("pointerenter", enter);
  for (const name of events) node.addEventListener(name, hide);
  // Scrolling moves the element from under its hint.
  window.addEventListener("scroll", hide, true);

  return {
    update(next: string) {
      text = next;
      if (box) box.textContent = next;
    },
    destroy() {
      hide();
      node.removeEventListener("pointerenter", enter);
      for (const name of events) node.removeEventListener(name, hide);
      window.removeEventListener("scroll", hide, true);
    },
  };
}
