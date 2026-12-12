export type BackendKind = "real" | "mock";

/**
 * `?backend=mock|real` wins, then `VITE_BACKEND`. Otherwise the real backend
 * inside Tauri and the mock in a plain browser.
 */
export function chooseBackend(query: string, env: string | undefined, inTauri: boolean): BackendKind {
  for (const wanted of [new URLSearchParams(query).get("backend"), env]) {
    if (wanted === "mock" || wanted === "real") return wanted;
  }
  return inTauri ? "real" : "mock";
}
