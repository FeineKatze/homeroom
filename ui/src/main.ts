// Placeholder. It shows that the backend answers, and nothing more.

import { api, backendKind } from "./api";

const app = document.getElementById("app")!;

async function show() {
  const today = new Date().toLocaleDateString("sv"); // YYYY-MM-DD, local
  const s = await api.commands.snapshot(today);
  app.textContent =
    `Placeholder. ${backendKind} backend: ${s.name}, ${s.tasks.length} tasks, ` +
    `${s.events.length} events, ${s.peers.length} peers.`;
}

const fail = (error: unknown) => (app.textContent = String(error));

await api.events.onCoreEvent(() => void show().catch(fail));
await show().catch(fail);
