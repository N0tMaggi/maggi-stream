import { mountApp } from "./app/mount.tsx";
import type { Platform } from "./platform/platform.ts";

async function selectPlatform(): Promise<Platform> {
  // Vite removes this branch, and with it the fakes, from production builds.
  if (import.meta.env.DEV && import.meta.env.VITE_FAKE === "1") {
    const { createFakePlatform } = await import("./dev/fakePlatform.ts");
    return createFakePlatform();
  }
  const { createWebPlatform } = await import("./platform/web.ts");
  return createWebPlatform();
}

mountApp(await selectPlatform());
