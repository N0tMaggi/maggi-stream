/** Which part of the Jellyfin API the browser may use. Everything else is refused. */

export type RouteKind = "json" | "playback-info" | "image" | "video" | "playlist" | "segment" | "subtitles" | "remote-subtitles";

interface Route {
  methods: readonly string[];
  pattern: RegExp;
  kind: RouteKind;
}

const ID = "[0-9a-f-]{32,36}";
/** Media source ids are usually item ids, but plugins may choose their own. */
const SOURCE_ID = "[0-9a-z_-]{1,128}";

/** Hash of the provider name and the id at the provider. None of these characters needs encoding. */
const REMOTE_SUBTITLE_ID = "[0-9a-f]{32}_[0-9a-z._~-]{1,512}";

const route = (methods: readonly string[], pattern: string, kind: RouteKind = "json"): Route => ({
  methods, kind, pattern: new RegExp(`^/${pattern}$`, "i"),
});

const READ = ["GET"];
const FILE = ["GET", "HEAD"];
const TOGGLE = ["POST", "DELETE"];

const ROUTES: readonly Route[] = [
  route(READ, "UserViews"),
  route(READ, "UserItems/Resume"),
  route(READ, "Items(/Latest)?"),
  route(READ, `Items/${ID}(/Similar)?`),
  route(READ, "Shows/NextUp"),
  route(READ, `Shows/${ID}/(Seasons|Episodes)`),
  route(READ, "Genres"),
  route(TOGGLE, `User(FavoriteItems|PlayedItems)/${ID}`),
  route(["POST"], "Sessions/Playing(/Progress|/Stopped)?"),
  route(["POST"], `Items/${ID}/PlaybackInfo`, "playback-info"),
  route(READ, `Items/${ID}/RemoteSearch/Subtitles/[a-z]{3}`, "remote-subtitles"),
  route(["POST"], `Items/${ID}/RemoteSearch/Subtitles/${REMOTE_SUBTITLE_ID}`, "remote-subtitles"),
  route(FILE, `Items/${ID}/Images/(Primary|Backdrop|Thumb|Logo)`, "image"),
  route(FILE, "UserImage", "image"),
  route(FILE, `Videos/${ID}/stream`, "video"),
  route(FILE, `Videos/${ID}/(master|main)\\.m3u8`, "playlist"),
  route(FILE, `Videos/${ID}/hls1/[0-9a-z_-]{1,64}/-?\\d{1,9}\\.(ts|mp4|m4s)`, "segment"),
  route(FILE, `Videos/${ID}/${SOURCE_ID}/Subtitles/\\d{1,4}(/\\d{1,19})?/Stream\\.vtt`, "subtitles"),
];

/** Encoded separators and double encoding have no legitimate use here. */
const SUSPICIOUS_ENCODING = /%(2f|5c|25|00)/i;

export interface AllowedRoute {
  /** Decoded path, safe to forward because it consists of characters from the patterns above only. */
  path: string;
  kind: RouteKind;
}

export function matchRoute(method: string, rawPath: string): AllowedRoute | "method-not-allowed" | null {
  if (SUSPICIOUS_ENCODING.test(rawPath)) return null;
  let path: string;
  try {
    path = decodeURIComponent(rawPath);
  } catch {
    return null;
  }
  const match = ROUTES.find(({ pattern }) => pattern.test(path));
  if (!match) return null;
  return match.methods.includes(method) ? { path, kind: match.kind } : "method-not-allowed";
}
