// The UI's only way to the backend. Import from here, never from
// @tauri-apps/api or ./bindings directly.

import { chooseBackend } from "./choose";
import { tauriBackend } from "./tauri";
import type { Backend } from "./backend";

export const backendKind = chooseBackend(
  globalThis.location?.search ?? "",
  import.meta.env.VITE_BACKEND,
  "__TAURI_INTERNALS__" in globalThis,
);

// Release builds leave the mock out unless they ask for it by VITE_BACKEND.
export const api: Backend =
  backendKind === "mock" && (import.meta.env.DEV || import.meta.env.VITE_BACKEND === "mock")
    ? (await import("./mock")).mockBackend
    : tauriBackend;

export { toAppError } from "./backend";
export type { Backend, Commands, CoreEvent, CoreEventOf, CoreEventType, Events, Unlisten } from "./backend";
// Values only travel from the shell to the UI, so these are the shapes as sent.
export type {
  ColorPreset_Serialize as ColorPreset,
  Note_Serialize as Note,
  NoteInfo_Serialize as NoteInfo,
  SavedNote_Serialize as SavedNote,
  Trashed_Serialize as Trashed,
  AppError,
  ConnPath,
  DiscoveryMode,
  ErrorCode,
  Item_Serialize as Item,
  ItemPage_Serialize as ItemPage,
  Kind,
  LogLine,
  PairingEnd,
  PairingOffer,
  PeerStatus_Serialize as PeerStatus,
  RevokedDevice_Serialize as RevokedDevice,
  Snapshot_Serialize as Snapshot,
  StartupStatus_Serialize as StartupStatus,
  StoredItem_Serialize as StoredItem,
  Day_Serialize as Day,
  Lesson_Serialize as Lesson,
  UntisWeek_Serialize as UntisWeek,
  CalendarPreview_Serialize as CalendarPreview,
  PreviewEntry_Serialize as PreviewEntry,
  ImportOptions_Deserialize as ImportOptions,
  Imported,
  ImportGroup,
  Reason,
  Skipped,
  WeekTable_Serialize as WeekTable,
  Colors,
  Identity,
  LessonStatus,
  Named_Serialize as Named,
  StatusColors,
  TimeUnit,
  UntisConfig,
  UntisOffer,
  TaskStatus,
  StoredAddr,
  When_Serialize as When,
} from "./bindings";
