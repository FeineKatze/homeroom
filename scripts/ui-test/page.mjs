// What runs inside the page. Sent to the real app as text, and called directly
// against the UI's stand-in backend, so it must not use anything from outside.
export function inPage(op, ...args) {
  const clean = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const shown = (el) => {
    for (let at = el; at && at !== document.documentElement; at = at.parentElement) {
      if (at.hidden || at.hasAttribute("inert")) return false;
      const parent = at.parentElement;
      if (parent?.tagName === "DETAILS" && !parent.open && at.tagName !== "SUMMARY") return false;
    }
    return true;
  };
  const textOf = (node) =>
    node.nodeType === 3 ? node.textContent : node.nodeType === 1 && shown(node) ? [...node.childNodes].map(textOf).join(" ") : "";
  const nameOf = (el) =>
    clean(el.getAttribute("aria-label") || el.labels?.[0]?.textContent || el.getAttribute("placeholder") || textOf(el));
  // { css, name?, starts?, contains?, in? }
  const all = (spec) => {
    const roots = spec.in ? all(spec.in) : [document];
    return roots
      .flatMap((root) => [...root.querySelectorAll(spec.css)])
      .filter(
        (el) =>
          shown(el) &&
          (spec.name === undefined || nameOf(el) === spec.name) &&
          (spec.starts === undefined || nameOf(el).startsWith(spec.starts)) &&
          (spec.contains === undefined || clean(textOf(el)).includes(spec.contains)),
      );
  };
  const [first, second] = args;
  switch (op) {
    case "all":
      return all(first);
    case "text":
      return clean(textOf(first ?? document.body));
    case "name":
      return nameOf(first);
    case "value":
      return first.value;
    case "checked":
      return first.checked;
    case "attribute":
      return first.getAttribute(second);
    case "style":
      return first.style.getPropertyValue(second).trim();
    case "theme":
      return document.documentElement.dataset.theme;
    case "choose":
      first.value = second;
      first.dispatchEvent(new Event("input", { bubbles: true }));
      first.dispatchEvent(new Event("change", { bubbles: true }));
      return first.value;
    default:
      throw new Error(`unknown operation ${op}`);
  }
}
