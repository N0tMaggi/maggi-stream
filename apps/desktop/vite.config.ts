import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vitest/config";

const path = (relative: string) => fileURLToPath(new URL(relative, import.meta.url));

/** Uses the page and styles of `apps/web`, but starts it with the desktop platform. */
function desktopEntry(): Plugin {
  const entry = path("./src/main.ts");
  return {
    name: "desktop-entry",
    enforce: "pre",
    resolveId: (id) => (id === "/src/main.tsx" ? entry : null),
  };
}

export default defineConfig(({ mode }) => ({
  root: mode === "test" ? path(".") : path("../web"),
  plugins: [desktopEntry(), react(), tailwindcss()],
  server: { port: 5174, strictPort: true, fs: { allow: [path("../..")] } },
  build: {
    outDir: path("./dist"),
    emptyOutDir: true,
    // WebView2 updates itself, older engines do not matter.
    target: "esnext",
    // Inlined assets would need `data:` in the content security policy.
    assetsInlineLimit: 0,
  },
  test: { environment: "jsdom" },
}));
