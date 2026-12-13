// What the backend says about this device, kept current for every component.

import { api, toAppError, type AppError, type Snapshot } from "./api";

export const app = $state<{
  status: "loading" | "ready" | "failed";
  snapshot?: Snapshot;
  /** Why the data could not be opened or read. */
  error?: AppError;
  /** A problem the backend reported that stays until the app restarts. */
  notice?: AppError;
}>({ status: "loading" });

export async function load() {
  try {
    const status = await api.commands.startupStatus();
    if (status.error) {
      app.status = "failed";
      app.error = status.error;
      return;
    }
    app.snapshot = await api.commands.snapshot();
    app.status = "ready";
    app.error = undefined;
  } catch (e) {
    app.status = "failed";
    app.error = toAppError(e);
  }
}

export async function retry() {
  app.status = "loading";
  await api.commands.retryStartup();
  await load();
}

/** Load, and reload on every change. Returns what stops it. */
export function start(): () => void {
  const stops = [
    api.events.onCoreEvent(() => void load()),
    api.events.onError((e) => {
      // Other errors, such as an unreachable device, only belong in the log.
      if (e.code === "newer_data") app.notice = { code: e.code, message: e.message };
    }),
  ];
  const onVisible = () => {
    if (document.visibilityState === "visible") void api.commands.refresh();
  };
  document.addEventListener("visibilitychange", onVisible);
  void Promise.all(stops).then(load);
  return () => {
    document.removeEventListener("visibilitychange", onVisible);
    for (const stop of stops) void stop.then((s) => s());
  };
}
