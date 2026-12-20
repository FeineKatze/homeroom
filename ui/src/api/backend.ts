// What the UI can ask of a backend. The UI talks to the backend only through
// this; see docs/ui-api.md for behaviour.

import type { AppError, Event, LogLine, commands } from "./bindings";

/** `Event` renamed: it would shadow the DOM's `Event`. */
export type CoreEvent = Event;
export type CoreEventType = CoreEvent["type"];
export type CoreEventOf<T extends CoreEventType> = Extract<CoreEvent, { type: T }>;

export type Unlisten = () => void;

/** One function per command. Failures reject with an [`AppError`]. */
export type Commands = typeof commands;

/**
 * Whatever a command rejected with, as an `AppError`. Tauri itself rejects
 * with a string, for instance on a wrong argument.
 */
export function toAppError(error: unknown): AppError {
  if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
    return error as AppError;
  }
  return { code: "internal", message: String(error) };
}

/** The subscribe function for each kind of core event. */
const EVENT_FUNCTIONS = {
  onListening: "listening",
  onPeerFound: "peer_found",
  onPaired: "paired",
  onConnected: "connected",
  onDisconnected: "disconnected",
  onSyncStarted: "sync_started",
  onSyncFinished: "sync_finished",
  onRevoked: "revoked",
  onPairingEnded: "pairing_ended",
  onPeerRenamed: "peer_renamed",
  onUntisOffered: "untis_offered",
  onUntisOfferEnded: "untis_offer_ended",
  onNameChanged: "name_changed",
  onDiscoveryChanged: "discovery_changed",
  onTasksChanged: "tasks_changed",
  onPeersChanged: "peers_changed",
  onInfo: "info",
  onError: "error",
} as const satisfies Record<string, CoreEventType>;

type EventFunctions = typeof EVENT_FUNCTIONS;

// Fails to compile if the core gains an event that has no function above.
type Unhandled = Exclude<CoreEventType, EventFunctions[keyof EventFunctions]>;
const allHandled: [Unhandled] extends [never] ? true : Unhandled = true;
void allHandled;

export type Events = {
  [K in keyof EventFunctions]: (
    handler: (event: CoreEventOf<EventFunctions[K]>) => void,
  ) => Promise<Unlisten>;
} & {
  /** Every core event, for refreshing on any change. */
  onCoreEvent: (handler: (event: CoreEvent) => void) => Promise<Unlisten>;
  onLog: (handler: (line: LogLine) => void) => Promise<Unlisten>;
};

export interface Backend {
  commands: Commands;
  events: Events;
}

/** Subscribe to one of the two raw channels. */
export type Listen = <T>(channel: string, handler: (payload: T) => void) => Promise<Unlisten>;

export function createEvents(listen: Listen, channels: { core: string; log: string }): Events {
  const onCoreEvent = (handler: (event: CoreEvent) => void) => listen(channels.core, handler);
  const typed = Object.fromEntries(
    Object.entries(EVENT_FUNCTIONS).map(([name, type]) => [
      name,
      (handler: (event: CoreEvent) => void) =>
        onCoreEvent((event) => {
          if (event.type === type) handler(event);
        }),
    ]),
  ) as unknown as Omit<Events, "onCoreEvent" | "onLog">;
  return {
    ...typed,
    onCoreEvent,
    onLog: (handler) => listen(channels.log, handler),
  };
}
