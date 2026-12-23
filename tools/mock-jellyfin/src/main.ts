import { fileURLToPath } from "node:url";
import { CLIPS } from "./clips.ts";
import { MediaStore } from "./media-store.ts";
import { createMockServer } from "./server.ts";

const HOST = "127.0.0.1";
const PORT = Number(process.env["MOCK_JELLYFIN_PORT"] ?? 8097);

const media = new MediaStore(fileURLToPath(new URL("../media", import.meta.url)));
await media.prepare(Object.values(CLIPS));
createMockServer(media).listen(PORT, HOST, () => {
  console.log(`Mock Jellyfin on http://${HOST}:${PORT}, users demo and guest, password like the name`);
});
