// Which layout is shown: the two panels of the desktop, or the phone's one.
// By the size of the window, not by the system, so that a narrow window in a
// browser shows the phone layout too.

/** The desktop window cannot get narrower than 760px. The second part is a phone on its side. */
const PHONE = "(max-width: 700px), (pointer: coarse) and (max-height: 520px)";

const query = globalThis.matchMedia?.(PHONE);

export const layout = $state({
  // A window that was never shown (a start at login) has no width, which says
  // nothing; showing it sends a change.
  phone: (query?.matches ?? false) && globalThis.innerWidth > 1,
  /** A field that takes text is focused, so the on-screen keyboard is probably up. */
  typing: false,
});

query?.addEventListener("change", (event) => (layout.phone = event.matches));

/** Fields that bring up the keyboard; the date and time fields open sheets instead. */
const TEXT =
  'textarea, input:not([type="checkbox"], [type="radio"], [type="color"], [type="button"], [inputmode="none"])';

const isText = (node: unknown) => node instanceof Element && node.matches(TEXT);

/** Scrolls the focused field into view, only as far as needed. Only a phone has
 * a keyboard that covers the page. */
function reveal() {
  const field = document.activeElement;
  if (layout.phone && field && isText(field))
    field.scrollIntoView?.({ block: "nearest" });
}

if (typeof document !== "undefined") {
  document.addEventListener("focusin", (event) => {
    if (!isText(event.target)) return;
    layout.typing = true;
    // With the keyboard already up, nothing resizes: show the field now.
    if (document.documentElement.classList.contains("keyboard")) reveal();
  });
  // A focused field that is taken away (a form that closes) sends no focusout.
  new MutationObserver(() => {
    if (layout.typing && !isText(document.activeElement)) layout.typing = false;
  }).observe(document.body, { childList: true, subtree: true });
  document.addEventListener("focusout", () => {
    // Moving from one field to the next is not leaving the keyboard.
    setTimeout(() => (layout.typing = isText(document.activeElement)), 100);
  });
}

/** The part of the page that is really visible: the keyboard shortens it, and
 * the web view may slide it down to reach the focused field. */
const visible = globalThis.visualViewport;
if (visible && typeof document !== "undefined") {
  const root = document.documentElement;
  // The tallest seen at this width is the height without a keyboard.
  let width = 0;
  let full = 0;
  const apply = () => {
    if (visible.width !== width) full = 0;
    width = visible.width;
    full = Math.max(full, visible.height);
    root.style.setProperty("--app-height", `${visible.height}px`);
    root.style.setProperty("--app-top", `${visible.offsetTop}px`);
    root.classList.toggle("keyboard", full - visible.height > 150);
    // Once the new height has been laid out.
    requestAnimationFrame(reveal);
  };
  visible.addEventListener("resize", apply);
  visible.addEventListener("scroll", apply);
  apply();
}
