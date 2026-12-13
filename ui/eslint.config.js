import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import globals from "globals";
import ts from "typescript-eslint";

export default ts.config(
  // bindings.ts is generated.
  { ignores: ["dist/", "src/api/bindings.ts"] },
  js.configs.recommended,
  ts.configs.recommended,
  svelte.configs.recommended,
  { languageOptions: { globals: { ...globals.browser, ...globals.node } } },
  {
    files: ["**/*.svelte", "**/*.svelte.ts"],
    languageOptions: { parserOptions: { parser: ts.parser } },
  },
  {
    // The UI reaches the backend and the platform only through these folders.
    files: ["src/**/*.{ts,svelte}"],
    ignores: ["src/api/**", "src/platform/**", "src/**/*.test.ts"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          patterns: [
            { group: ["@tauri-apps/*"], message: "Use src/api or src/platform." },
            { group: ["**/api/bindings", "**/api/tauri", "**/api/mock"], message: "Import from src/api." },
          ],
        },
      ],
    },
  },
);
