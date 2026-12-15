// Which layout is shown: the two panels of the desktop, or the phone's one.
// By the size of the window, not by the system, so that a narrow window in a
// browser shows the phone layout too.

/** The desktop window cannot get narrower than 760px. The second part is a phone on its side. */
const PHONE = "(max-width: 700px), (pointer: coarse) and (max-height: 520px)";

const query = globalThis.matchMedia?.(PHONE);

export const layout = $state({ phone: query?.matches ?? false });

query?.addEventListener("change", (event) => (layout.phone = event.matches));
