// The real backend, inside the Tauri app.

import { listen } from "@tauri-apps/api/event";

import { createEvents, type Backend } from "./backend";
import { CORE_EVENT, LOG_EVENT, commands } from "./bindings";

export const tauriBackend: Backend = {
  commands,
  events: createEvents(
    <T>(channel: string, handler: (payload: T) => void) =>
      listen<T>(channel, (event) => handler(event.payload)),
    { core: CORE_EVENT, log: LOG_EVENT },
  ),
};
