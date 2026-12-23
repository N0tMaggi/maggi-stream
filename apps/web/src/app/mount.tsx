import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import "./app.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";
import type { Platform } from "../platform/platform.ts";
import { App } from "./App.tsx";
import { routes } from "./routes.tsx";

/** Entry point shared by the website and the desktop app. */
export function mountApp(platform: Platform): void {
  const root = document.getElementById("root");
  if (!root) throw new Error("#root is missing");
  createRoot(root).render(
    <StrictMode>
      <App platform={platform} router={createBrowserRouter(routes)} />
    </StrictMode>,
  );
}
