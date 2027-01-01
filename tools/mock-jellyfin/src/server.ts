import { randomBytes } from "node:crypto";
import { createServer } from "node:http";
import type { IncomingMessage, Server, ServerResponse } from "node:http";
import { backdrop, portrait, poster } from "./artwork.ts";
import { toItem, toItemDetails } from "./dto.ts";
import { idOf } from "./ids.ts";
import { childrenOf, findItem, ITEMS, LIBRARIES } from "./library.ts";
import type { Item } from "./library.ts";
import type { MediaStore } from "./media-store.ts";
import { Parameters } from "./parameters.ts";
import { playbackInfo } from "./playback.ts";
import type { PlaybackInfoRequest } from "./playback.ts";
import { page, queryItems } from "./query.ts";
import { ExternalSubtitles, FAILING_LANGUAGE, searchSubtitles } from "./remote-subtitles.ts";
import type { Identity } from "./sessions.ts";
import { mainPlaylist, masterPlaylist, segmentPath, sendFile } from "./streaming.ts";
import { webVtt } from "./subtitles.ts";
import { SyncPlayServer } from "./sync-play-routes.ts";
import { UserDataStore } from "./user-data.ts";
import { canSee, USERS } from "./users.ts";
import type { User } from "./users.ts";
import { isWebSocketRequest, refuse } from "./web-socket.ts";

const PLAYLIST_TYPE = "application/x-mpegURL";
const MAX_REPORTS = 200;

interface Context {
  request: IncomingMessage;
  response: ServerResponse;
  /** Path parameters. */
  path: string[];
  search: string;
  parameters: Parameters;
  token: string;
  user: User | undefined;
  deviceId: string;
  authorization: Parameters;
  /** Who this is for a group. */
  identity: Identity | undefined;
}

interface PlaybackReport {
  ItemId?: string;
  PositionTicks?: number;
  IsPaused?: boolean;
  NowPlayingQueue?: { Id?: string }[];
}

type Handler = (context: Context) => void | Promise<void>;

interface Route {
  method: string;
  pattern: RegExp;
  handler: Handler;
  isPublic: boolean;
}

function json(response: ServerResponse, body: unknown): void {
  response.writeHead(200, { "Content-Type": "application/json; charset=utf-8" }).end(JSON.stringify(body));
}

function text(response: ServerResponse, type: string, body: string): void {
  response.writeHead(200, { "Content-Type": type, "Content-Length": Buffer.byteLength(body) }).end(body);
}

const empty = (response: ServerResponse, status = 204): void => void response.writeHead(status).end();

async function readJson<T>(request: IncomingMessage): Promise<T> {
  let body = "";
  for await (const chunk of request.setEncoding("utf8")) body += String(chunk);
  return JSON.parse(body || "{}") as T;
}

/** Reads the `MediaBrowser Client="...", Token="..."` scheme. */
function parseAuthorization(header = ""): Parameters {
  const fields = [...header.replace(/^MediaBrowser /i, "").matchAll(/(\w+)="?([^",]*)"?/g)];
  return new Parameters(fields.map(([, name, value]) => `${name}=${value}`).join("&"));
}

export function createMockServer(media: MediaStore, environment: Readonly<Record<string, string | undefined>> = {}): Server {
  const together = new SyncPlayServer(environment);
  const users = new UserDataStore();
  const external = new ExternalSubtitles();
  const tokens = new Map<string, Identity>();
  const reports: { event: string; at: string; body: PlaybackReport }[] = [];
  const routes: Route[] = [];
  const route = (method: string, pattern: string, handler: Handler, isPublic = false): void => {
    const source = pattern.replaceAll("{id}", "([0-9a-f-]{32,36})").replaceAll("{index}", "(-?\\d+)").replaceAll("{name}", "([^/]+)");
    routes.push({ method, pattern: new RegExp(`^${source}$`, "i"), handler, isPublic });
  };
  const open = (method: string, pattern: string, handler: Handler): void => route(method, pattern, handler, true);

  const list = ({ response, parameters, user }: Context, all: readonly Item[]): void => {
    const items = all.filter((item) => !user || canSee(user, item));
    json(response, { Items: page(items, parameters).map((item) => toItem(item, users)), TotalRecordCount: items.length, StartIndex: 0 });
  };
  const withItem = (handler: (item: Item, context: Context) => void | Promise<void>): Handler => (context) => {
    const item = findItem(context.path[0]);
    // Images and media are open, so there is not always a user.
    return item && (!context.user || canSee(context.user, item)) ? handler(item, context) : empty(context.response, 404);
  };
  const clipOf = (item: Item, parameters: Parameters) =>
    (item.versions.find(({ id }) => id === parameters.get("MediaSourceId")) ?? item.versions[0])?.clip;

  open("GET", "/System/Info/Public", ({ response }) =>
    json(response, { ServerName: "Mock Jellyfin", Version: together.settings.reportedVersion ?? "10.11.0", ProductName: "Jellyfin Server", Id: "mock", StartupWizardCompleted: true }));
  open("POST", "/Users/AuthenticateByName", async ({ request, response, deviceId, authorization }) => {
    const { Username, Pw } = await readJson<{ Username?: string; Pw?: string }>(request);
    if (!deviceId) return empty(response, 400);
    const user = USERS.find(({ Name }) => Name === Username?.toLowerCase());
    if (!user || Pw !== user.Name) return empty(response, 401);
    const token = randomBytes(16).toString("hex");
    tokens.set(token, { user, deviceId, client: authorization.get("Client") ?? "", device: authorization.get("Device") ?? "" });
    json(response, { User: user, AccessToken: token, ServerId: "mock" });
  });
  route("GET", "/Users/Me", ({ response, user }) => json(response, user));
  route("POST", "/Sessions/Logout", ({ response, token }) => {
    const identity = tokens.get(token);
    tokens.delete(token);
    if (identity) together.sessions.end(together.sessions.of(identity));
    empty(response);
  });

  route("GET", "/UserViews", ({ response, user }) => {
    const libraries = LIBRARIES.filter(({ id }) => !user || user.Policy.EnableAllFolders || user.Policy.EnabledFolders.includes(id));
    json(response, {
      Items: libraries.map(({ id, name, collectionType }) => ({ Id: id, Name: name, Type: "CollectionFolder", CollectionType: collectionType, IsFolder: true })),
      TotalRecordCount: libraries.length, StartIndex: 0,
    });
  });
  route("GET", "/Items", (context) => list(context, queryItems(context.parameters, users)));
  route("GET", "/Items/Latest", ({ response, parameters, user }) => {
    const parentId = parameters.get("ParentId");
    const items = ITEMS.filter((item) => (item.type === "Movie" || item.type === "Series") && (!parentId || item.libraryId === parentId) && (!user || canSee(user, item)))
      .sort((a, b) => b.addedAt - a.addedAt);
    json(response, page(items, parameters).map((item) => toItem(item, users)));
  });
  route("GET", "/Items/{id}", withItem((item, { response }) => json(response, toItemDetails(item, users, media, external))));
  route("GET", "/Items/{id}/Similar", withItem((item, context) =>
    list(context, ITEMS.filter((other) => other.id !== item.id && other.type === item.type && other.genres.some((genre) => item.genres.includes(genre))))));
  // As in Jellyfin, every version is an item of its own here.
  const ownsVersion = (id = ""): boolean => ITEMS.some(({ versions }) => versions.some((version) => version.id === id.replaceAll("-", "")));
  route("GET", "/Items/{id}/RemoteSearch/Subtitles/{name}", ({ response, user, path: [id, language = ""] }) => {
    if (!user?.Policy.EnableSubtitleManagement) return empty(response, 403);
    if (!ownsVersion(id)) return empty(response, 404);
    if (language === FAILING_LANGUAGE) return empty(response, 500);
    json(response, searchSubtitles(language));
  });
  route("POST", "/Items/{id}/RemoteSearch/Subtitles/{name}", ({ response, user, path: [id = "", subtitleId = ""] }) => {
    if (!user?.Policy.EnableSubtitleManagement) return empty(response, 403);
    if (!ownsVersion(id)) return empty(response, 404);
    external.download(id.replaceAll("-", ""), subtitleId);
    empty(response);
  });
  route("GET", "/Genres", ({ response, parameters }) => {
    const parentId = parameters.get("ParentId");
    const names = new Set(ITEMS.filter((item) => !parentId || item.libraryId === parentId).flatMap((item) => item.genres));
    json(response, { Items: [...names].sort().map((name) => ({ Id: idOf(`genre:${name}`), Name: name, Type: "Genre" })), TotalRecordCount: names.size });
  });
  route("GET", "/UserItems/Resume", (context) => list(context, users.resumable()));
  route("GET", "/Shows/NextUp", (context) => list(context, users.nextUp(context.parameters.flag("EnableResumable") ?? true)));
  route("GET", "/Shows/{id}/Seasons", withItem((item, context) => list(context, childrenOf(item.id, "Season"))));
  route("GET", "/Shows/{id}/Episodes", withItem((item, context) =>
    list(context, childrenOf(context.parameters.get("SeasonId")?.replaceAll("-", "") ?? item.id, "Episode"))));

  for (const [method, value] of [["POST", true], ["DELETE", false]] as const) {
    route(method, "/UserFavoriteItems/{id}", withItem((item, { response }) => {
      users.setFavorite(item, value);
      json(response, toItem(item, users).UserData);
    }));
    route(method, "/UserPlayedItems/{id}", withItem((item, { response }) => {
      users.setPlayed(item, value);
      json(response, toItem(item, users).UserData);
    }));
  }

  /** A new group starts with what its first member is playing. */
  const notePlaying = (identity: Identity, report: PlaybackReport | null): void => {
    const session = together.sessions.of(identity);
    const item = findItem(report?.ItemId);
    session.nowPlaying = report && item ? {
      itemId: item.id, positionTicks: report.PositionTicks ?? 0, isPaused: report.IsPaused ?? false,
      queue: report.NowPlayingQueue?.map(({ Id = "" }) => Id.replaceAll("-", "").toLowerCase()) ?? session.nowPlaying?.queue ?? [],
    } : null;
  };
  for (const [suffix, event] of [["", "start"], ["/Progress", "progress"], ["/Stopped", "stop"]] as const) {
    route("POST", `/Sessions/Playing${suffix}`, async ({ request, response, identity }) => {
      const body = await readJson<PlaybackReport>(request);
      reports.push({ event, at: new Date().toISOString(), body });
      reports.splice(0, reports.length - MAX_REPORTS);
      if (event === "stop") users.stop(body.ItemId ?? "", (body.PositionTicks ?? 0) / 10_000_000);
      if (identity) notePlaying(identity, event === "stop" ? null : body);
      empty(response);
    });
  }
  // Not part of Jellyfin: shows what the player has reported.
  open("GET", "/mock/reports", ({ response }) => json(response, reports));

  open("GET", "/GetUtcTime", ({ response }) => together.utcTime(response));
  for (const method of ["GET", "POST"]) {
    route(method, "/SyncPlay/{name}", ({ request, response, identity, path: [name = ""] }) =>
      (identity ? together.handle(request, response, name, identity) : empty(response, 401)));
  }
  // Not part of Jellyfin: trouble on request, and a look inside.
  for (const method of ["GET", "POST", "DELETE"]) {
    open(method, "/__mock/{name}", ({ request, response, parameters, path: [name = ""] }) =>
      together.control(request, response, name, Number(parameters.get("after") ?? 0)));
  }

  route("POST", "/Items/{id}/PlaybackInfo", withItem(async (item, { request, response, token, deviceId }) =>
    json(response, playbackInfo(item, await readJson<PlaybackInfoRequest>(request), media, external, token, deviceId))));
  // Like Jellyfin, images and media are readable without a token.
  open("GET", "/Videos/{id}/stream", withItem(async (item, { request, response, parameters }) => {
    const clip = clipOf(item, parameters);
    if (!clip) return empty(response, 404);
    await sendFile(request, response, media.path(clip), clip.container === "mkv" ? "video/x-matroska" : "video/mp4");
  }));
  route("GET", "/Videos/{id}/master.m3u8", withItem((item, { response, search, parameters }) => {
    const clip = clipOf(item, parameters);
    return clip ? text(response, PLAYLIST_TYPE, masterPlaylist(clip, search, parameters)) : empty(response, 404);
  }));
  route("GET", "/Videos/{id}/main.m3u8", withItem((item, { response, search, parameters }) => {
    const clip = clipOf(item, parameters);
    return clip ? text(response, PLAYLIST_TYPE, mainPlaylist(clip, search, parameters.get("SegmentContainer") === "ts" ? "ts" : "mp4")) : empty(response, 404);
  }));
  open("GET", "/Videos/{id}/hls1/main/{index}\\.(mp4|ts)", withItem(async (item, { request, response, path, parameters }) => {
    const clip = clipOf(item, parameters);
    const container = path[2] === "ts" ? "ts" : "mp4";
    const file = clip && await segmentPath(media, clip, path[1] ?? "", container, parameters);
    return file ? sendFile(request, response, file, container === "ts" ? "video/mp2t" : "video/mp4") : empty(response, 404);
  }));
  route("GET", "/Videos/{id}/{id}/Subtitles/{index}(?:/\\d+)?/Stream\\.vtt", withItem((item, { response, path }) => {
    const clip = item.versions.find(({ id }) => id === path[1])?.clip;
    if (!clip) return empty(response, 404);
    const languages = [
      ...clip.subtitles.map(({ codec, language }) => (codec === "subrip" ? language : null)),
      ...external.of(path[1] ?? "").map(({ language }) => language),
    ];
    const language = languages[Number(path[2]) - 1 - clip.audio.length];
    if (!language) return empty(response, 404);
    text(response, "text/vtt; charset=utf-8", webVtt(language, clip.seconds));
  }));

  open("GET", "/Items/{id}/Images/(Primary|Backdrop|Thumb)", ({ response, path: [id = "", type = ""] }) => {
    const item = findItem(id);
    const person = item ? undefined : ITEMS.flatMap(({ people }) => people).find((candidate) => candidate.id === id);
    if (person) return text(response, "image/svg+xml", portrait(person.name));
    if (!item) return empty(response, 404);
    const isWide = type.toLowerCase() !== "primary" || item.type === "Episode";
    const title = item.type === "Season" ? `${findItem(item.seriesId)?.name ?? ""} ${item.name}` : item.name;
    text(response, "image/svg+xml", isWide ? backdrop(title) : poster(title, `${item.year}  ${item.genres.join(", ")}`));
  });
  open("GET", "/UserImage", ({ response }) => text(response, "image/svg+xml", portrait("DEMO")));

  /** What a request says about its sender. Missing parts come from the sign-in. */
  const sender = (request: IncomingMessage, parameters: Parameters) => {
    const authorization = parseAuthorization(request.headers.authorization);
    const token = authorization.get("Token") ?? parameters.get("ApiKey") ?? parameters.get("api_key") ?? "";
    const signIn = tokens.get(token);
    const identity = signIn && {
      user: signIn.user, client: authorization.get("Client") || signIn.client,
      deviceId: authorization.get("DeviceId") || signIn.deviceId, device: authorization.get("Device") || signIn.device,
    };
    return { authorization, token, identity };
  };

  // Everything else with an `Upgrade` header is a normal request, as it was without web sockets.
  const server = createServer({ shouldUpgradeCallback: isWebSocketRequest }, (request, response) => {
    const url = new URL(request.url ?? "/", "http://mock");
    const parameters = new Parameters(url.search);
    const { authorization, token, identity } = sender(request, parameters);
    const method = request.method === "HEAD" ? "GET" : request.method;
    const match = routes.find((candidate) => candidate.method === method && candidate.pattern.test(url.pathname));
    if (!match) return empty(response, 404);
    if (!match.isPublic && !identity) return empty(response, 401);
    const path = match.pattern.exec(url.pathname)?.slice(1).map((value) => value ?? "") ?? [];
    Promise.resolve(match.handler({
      request, response, path, search: url.search, parameters, token, authorization, identity, user: identity?.user,
      deviceId: authorization.get("DeviceId") ?? "",
    })).catch((error: unknown) => {
      console.error(error);
      if (response.headersSent) response.destroy();
      else empty(response, 500);
    });
  });
  server.on("upgrade", (request, socket, head) => {
    socket.on("error", () => {});
    const url = new URL(request.url ?? "/", "http://mock");
    const { identity } = sender(request, new Parameters(url.search));
    if (!isWebSocketRequest(request) || url.pathname.toLowerCase() !== "/socket") return refuse(socket, 404, "Not Found");
    if (!identity) return refuse(socket, 403, "Forbidden");
    if (together.settings.values.refusesSockets) return refuse(socket, 503, "Service Unavailable");
    together.sessions.connect(identity, request, socket, head);
  });
  return server;
}
