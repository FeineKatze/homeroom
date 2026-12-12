// The Android back button. Whatever can be closed (a dialog, a detail view)
// registers a handler while it is open; the newest one gets the press.
//
//   onMount(() => onBack(close));   // returns the function that removes it
//
// With nothing registered the app does not listen, so Android does what it
// normally does: leave the app. Never called on other platforms.

import { onBackButtonPress } from "@tauri-apps/api/app";

type Handler = () => void;

const stack: Handler[] = [];
let listener: { unregister: () => Promise<void> } | undefined;
let queue = Promise.resolve();

const supported = () =>
  "__TAURI_INTERNALS__" in globalThis && navigator.userAgent.includes("Android");

/** Start or stop listening to match the stack, one change at a time. */
function sync() {
  if (!supported()) return;
  queue = queue
    .then(async () => {
      if (stack.length && !listener) {
        listener = await onBackButtonPress(() => stack.at(-1)?.());
      } else if (!stack.length && listener) {
        await listener.unregister();
        listener = undefined;
      }
    })
    .catch((error) => console.error("back button:", error));
}

export function onBack(handler: Handler): () => void {
  stack.push(handler);
  sync();
  return () => {
    const index = stack.lastIndexOf(handler);
    if (index >= 0) stack.splice(index, 1);
    sync();
  };
}
