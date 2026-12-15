// Settings from the environment, or from .env.local next to the package.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

try {
  for (const line of readFileSync(join(root, ".env.local"), "utf8").split("\n")) {
    const m = /^\s*([A-Z_]+)\s*=\s*(.*?)\s*$/.exec(line);
    if (m && !line.trim().startsWith("#") && !(m[1] in process.env)) process.env[m[1]] = m[2].replace(/^["']|["']$/g, "");
  }
} catch {
  // No file: the environment alone.
}

export const config = {
  server: process.env.UNTIS_SERVER ?? "my-school.webuntis.com",
  school: process.env.UNTIS_SCHOOL ?? "my-school",
  user: process.env.UNTIS_USER ?? "",
  password: process.env.UNTIS_PASSWORD ?? "",
  samples: join(root, "samples"),
};

export const hasLogin = () => !!(config.user && config.password);
