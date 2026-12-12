// The UI's only way to the backend. Import from here, never from
// @tauri-apps/api or ./bindings directly.

import { tauriBackend } from "./tauri";
import type { Backend } from "./backend";

export const api: Backend = tauriBackend;

export type { Backend, Commands, CoreEvent, CoreEventOf, CoreEventType, Events, Unlisten } from "./backend";
// Values only travel from the shell to the UI, so these are the shapes as sent.
export type {
  ConnPath,
  DiscoveryMode,
  Item_Serialize as Item,
  LogLine,
  PairingOffer,
  PeerStatus_Serialize as PeerStatus,
  Snapshot_Serialize as Snapshot,
  StoredAddr,
  When_Serialize as When,
} from "./bindings";
