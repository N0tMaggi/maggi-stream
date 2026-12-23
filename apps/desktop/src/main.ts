import { mountApp } from "../../web/src/app/mount.tsx";
import { installFullscreen } from "./fullscreen.ts";
import { hideBrowserMenu } from "./browserMenu.ts";
import { createDesktopPlatform } from "./platform.ts";

installFullscreen();
hideBrowserMenu();
mountApp(await createDesktopPlatform());
