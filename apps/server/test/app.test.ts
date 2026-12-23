import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { request as httpRequest } from "node:http";
import type { RequestListener } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { call, ITEM, SAME_ORIGIN, signInAs, startHarness, TOKEN } from "./harness.ts";
import type { Harness } from "./harness.ts";

let harness: Harness;
const start = async (handler?: RequestListener, env?: Record<string, string>): Promise<Harness> => {
  harness = await startHarness(handler, env);
  return harness;
};
afterEach(() => harness.close());

describe("session", () => {
  it("signs in, reports the user and signs out at Jellyfin", async () => {
    const { port, upstream } = await start((request, response) =>
      response.end(request.url === "/base/Users/Me" ? JSON.stringify({ Id: "u1", Name: "demo", PrimaryImageTag: "t", Policy: { EnableSubtitleManagement: true } }) : ""));
    const signedIn = await signInAs(port);
    expect(signedIn.status).toBe(200);
    expect(signedIn.body).not.toContain(TOKEN);
    expect(upstream[0]?.headers.authorization).toMatch(/^MediaBrowser Client="maggi-stream", Device="Web%20browser", DeviceId="[\w-]{36}", Version="[\d.]+"$/);

    const cookie = signedIn.headers["set-cookie"]?.[0]?.split(";")[0] ?? "";
    const session = await call(port, "/api/session", { headers: { Cookie: cookie } });
    expect(JSON.parse(session.body)).toEqual({ user: { id: "u1", name: "demo", avatarTag: "t", canManageSubtitles: true } });
    expect(upstream[1]?.headers.authorization).toContain(`Token="${TOKEN}"`);

    const signedOut = await call(port, "/api/session", { method: "DELETE", headers: { ...SAME_ORIGIN, Cookie: cookie } });
    expect(signedOut.status).toBe(204);
    expect(signedOut.headers["set-cookie"]?.[0]).toContain("Max-Age=0");
    expect(upstream[2]).toMatchObject({ method: "POST", url: "/base/Sessions/Logout" });
  });

  it("uses a new device for every sign-in", async () => {
    const { port, upstream } = await start();
    await signInAs(port);
    await signInAs(port);
    expect(upstream[0]?.headers.authorization).not.toBe(upstream[1]?.headers.authorization);
  });

  it("clears the cookie when Jellyfin has revoked the token", async () => {
    const { port, signIn } = await start((_request, response) => { response.statusCode = 401; response.end(); });
    const cookie = await signIn();
    const session = await call(port, "/api/session", { headers: { Cookie: cookie } });
    expect(session.body).toBe('{"user":null}');
    expect(session.headers["set-cookie"]?.[0]).toContain("Max-Age=0");
    expect((await call(port, "/api/jf/UserViews", { headers: { Cookie: cookie } })).status).toBe(401);
  });

  it("limits failed attempts per address, but not successful ones", async () => {
    const { port } = await start(undefined, { TRUSTED_PROXIES: "1" });
    const from = (ip: string) => ({ ...SAME_ORIGIN, "X-Forwarded-For": `9.9.9.9, ${ip}` });
    for (let index = 0; index < 12; index += 1) expect((await signInAs(port, "demo", "demo", from("1.1.1.1"))).status).toBe(200);
    for (let index = 0; index < 10; index += 1) expect((await signInAs(port, `u${index}`, "bad", from("1.1.1.1"))).status).toBe(401);
    const blocked = await signInAs(port, "demo", "demo", from("1.1.1.1"));
    expect(blocked.status).toBe(429);
    expect(Number(blocked.headers["retry-after"])).toBeGreaterThan(0);
    expect(JSON.parse(blocked.body)).toMatchObject({ error: { code: "rate-limited" } });
    expect((await signInAs(port, "demo", "demo", from("2.2.2.2"))).status).toBe(200);
  });

  it("slows attempts on one username down without locking its owner out", async () => {
    const { port } = await start(undefined, { TRUSTED_PROXIES: "1" });
    const attempt = (index: number, name: string, password: string) =>
      signInAs(port, name, password, { ...SAME_ORIGIN, "X-Forwarded-For": `10.0.0.${index}` });
    for (let index = 0; index < 30; index += 1) expect((await attempt(index, "Demo", "bad")).status).toBe(401);
    const startedAt = performance.now();
    expect((await attempt(31, " demo ", "demo")).status).toBe(200);
    expect(performance.now() - startedAt).toBeGreaterThan(1_900);
  });

  it("lets a browser that signed in before skip the queue", async () => {
    const { port } = await start(undefined, { TRUSTED_PROXIES: "1" });
    const device = (await signInAs(port)).headers["set-cookie"]?.[1]?.split(";")[0] ?? "";
    expect(device).toMatch(/^__Host-maggi_stream_device=/);
    const attempt = (index: number, headers = {}) =>
      signInAs(port, "demo", "demo", { ...SAME_ORIGIN, "X-Forwarded-For": `10.0.1.${index}`, ...headers });
    for (let index = 0; index < 30; index += 1) await signInAs(port, "demo", "bad", { ...SAME_ORIGIN, "X-Forwarded-For": `10.0.0.${index}` });
    const strangers = Array.from({ length: 6 }, (_, index) => attempt(index));
    const startedAt = performance.now();
    expect((await attempt(99, { Cookie: device })).status).toBe(200);
    expect(performance.now() - startedAt).toBeLessThan(1_000);
    expect((await Promise.race(strangers)).status).toBe(429);
    for (let index = 0; index < 9; index += 1) await attempt(100 + index, { Cookie: device });
    expect((await attempt(120, { Cookie: device })).status).toBe(429);
  });

  it("limits attempts per IPv6 /48", async () => {
    const { port } = await start(undefined, { TRUSTED_PROXIES: "1" });
    const attempt = (index: number) =>
      signInAs(port, `user${index}`, "bad", { ...SAME_ORIGIN, "X-Forwarded-For": `2001:db8:1:${index.toString(16)}::1` });
    for (let index = 0; index < 40; index += 1) expect((await attempt(index)).status).toBe(401);
    expect((await attempt(41)).status).toBe(429);
  });

  it("tells Jellyfin the validated address of the visitor", async () => {
    const { port, upstream } = await start(undefined, { TRUSTED_PROXIES: "1" });
    await signInAs(port, "demo", "demo", { ...SAME_ORIGIN, "X-Forwarded-For": "127.0.0.1, 1.1.1.1" });
    expect(upstream[0]?.headers["x-forwarded-for"]).toBe("1.1.1.1");
  });

  it("rejects malformed and oversized requests", async () => {
    const { port, upstream } = await start();
    const post = (body: string, type = "application/json") =>
      call(port, "/api/session", { method: "POST", headers: { ...SAME_ORIGIN, "Content-Type": type }, body });
    expect((await post("{")).status).toBe(400);
    expect((await post('{"username":"a"}')).status).toBe(400);
    expect((await post("{}", "text/plain")).status).toBe(415);
    expect((await post(JSON.stringify({ username: "a", password: "b".repeat(5000) }))).status).toBe(413);
    expect(upstream).toHaveLength(0);
  });
});

describe("origin check", () => {
  it.each([
    [{ "Sec-Fetch-Site": "cross-site" }, 403],
    [{ "Sec-Fetch-Site": "same-site" }, 403],
    [{ "Sec-Fetch-Site": "cross-site", Origin: "http://app.test", Host: "app.test" }, 403],
    [{ Origin: "http://evil.test", Host: "app.test" }, 403],
    [{ Origin: "null", Host: "app.test" }, 403],
    [{}, 403],
    [{ Origin: "https://app.test", Host: "app.test" }, 200],
    [{ "Sec-Fetch-Site": "same-origin" }, 200],
  ])("answers a sign-in with %j with %i", async (headers, status) => {
    const { port } = await start();
    expect((await signInAs(port, "demo", "demo", { "Content-Type": "application/json", ...headers })).status).toBe(status);
  });

  it("also guards the proxy", async () => {
    const { port, signIn, upstream } = await start();
    const headers = { Cookie: await signIn(), "Sec-Fetch-Site": "cross-site" };
    expect((await call(port, `/api/jf/UserPlayedItems/${ITEM}`, { method: "POST", headers })).status).toBe(403);
    expect(upstream).toHaveLength(1);
  });
});

describe("proxy", () => {
  it("needs a session", async () => {
    const { port, upstream } = await start();
    expect((await call(port, "/api/jf/UserViews")).status).toBe(401);
    expect((await call(port, "/api/jf/UserViews", { headers: { Cookie: "__Host-maggi_stream=forged" } })).status).toBe(401);
    expect(upstream).toHaveLength(0);
  });

  it("never forwards paths outside of the allowlist", async () => {
    const { port, signIn, upstream } = await start();
    const headers = { Cookie: await signIn() };
    for (const path of ["/System/Info", "/Items/../System/Info", "/Items/%2e%2e/System/Info", "/Items%2f..%2fUsers", "//Users"]) {
      expect((await call(port, `/api/jf${path}`, { headers })).status).toBe(404);
    }
    expect(upstream).toHaveLength(1);
  });

  it("replaces credentials and drops foreign headers", async () => {
    const { port, signIn, upstream } = await start((_request, response) => {
      response.setHeader("Set-Cookie", "upstream=1");
      response.setHeader("Server", "Kestrel");
      response.setHeader("Access-Control-Allow-Origin", "*");
      response.end("{}");
    });
    const answer = await call(port, "/api/jf/Items?api_key=foreign&ApiKey=foreign&Limit=5", {
      headers: { Cookie: await signIn(), Authorization: "MediaBrowser Token=foreign", "X-Emby-Token": "foreign" },
    });
    expect(upstream[1]?.url).toBe("/base/Items?Limit=5");
    expect(JSON.stringify(upstream[1]?.headers)).not.toMatch(/foreign|cookie/i);
    expect(upstream[1]?.headers.authorization).toContain(`Token="${TOKEN}"`);
    expect(answer.headers).not.toHaveProperty("set-cookie");
    expect(answer.headers).not.toHaveProperty("server");
    expect(answer.headers).not.toHaveProperty("access-control-allow-origin");
  });

  it("passes ranges through in both directions", async () => {
    const { port, signIn } = await start((request, response) => {
      expect(request.headers.range).toBe("bytes=2-4");
      response.writeHead(206, { "Content-Range": "bytes 2-4/10", "Accept-Ranges": "bytes", "Content-Length": 3, "Content-Type": "video/mp4" });
      response.end("cde");
    });
    const answer = await call(port, `/api/jf/Videos/${ITEM}/stream?Static=true`, { headers: { Cookie: await signIn(), Range: "bytes=2-4" } });
    expect(answer).toMatchObject({ status: 206, body: "cde" });
    expect(answer.headers).toMatchObject({ "content-range": "bytes 2-4/10", "accept-ranges": "bytes", "content-length": "3" });
  });

  it("removes tokens from playlists and playback info", async () => {
    const { port, signIn } = await start((request, response) => {
      response.setHeader("Content-Type", request.method === "POST" ? "application/json" : "application/x-mpegURL");
      response.end(request.method === "POST"
        ? JSON.stringify({ MediaSources: [{ TranscodingUrl: `/videos/x/master.m3u8?A=1&ApiKey=${TOKEN}` }] })
        : `#EXTM3U\nhls1/main/0.ts?A=1&ApiKey=${TOKEN}&runtimeTicks=0\n`);
    });
    const headers = { ...SAME_ORIGIN, Cookie: await signIn() };
    const playlist = await call(port, `/api/jf/Videos/${ITEM}/main.m3u8?A=1`, { headers });
    expect(playlist.body).toBe("#EXTM3U\nhls1/main/0.ts?A=1&runtimeTicks=0\n");
    expect(playlist.headers["content-length"]).toBe(String(playlist.body.length));
    const info = await call(port, `/api/jf/Items/${ITEM}/PlaybackInfo`, { method: "POST", headers, body: "{}" });
    expect(info.body).toContain("master.m3u8?A=1");
    expect(info.body).not.toContain(TOKEN);
  });

  it.each(["Images/Primary?tag=a", "Images/Primary"])("refuses %s for a revoked session", async (image) => {
    const { port, signIn, upstream } = await start((request, response) => {
      response.statusCode = request.url === "/base/Users/Me" ? 401 : 200;
      response.end("secret");
    });
    const answer = await call(port, `/api/jf/Items/${ITEM}/${image}`, { headers: { Cookie: await signIn() } });
    expect(answer.status).toBe(401);
    expect(answer.headers["set-cookie"]?.[0]).toContain("Max-Age=0");
    expect(upstream.some(({ url }) => url.includes("/Images/"))).toBe(false);
  });

  it("refuses videos of items the user may not see", async () => {
    const hidden = "f".repeat(32);
    const { port, signIn, upstream } = await start((request, response) => {
      response.statusCode = request.url === `/base/Items/${hidden}` ? 404 : 200;
      response.end("secret");
    });
    const headers = { Cookie: await signIn() };
    for (const path of [`${hidden}/stream`, `${hidden}/main.m3u8`, `${hidden}/hls1/main/0.ts`]) {
      expect((await call(port, `/api/jf/Videos/${path}`, { headers })).status).toBe(404);
    }
    expect(upstream.some(({ url }) => url.includes("/Videos/"))).toBe(false);
  });

  it("limits subtitle requests per address and keeps other sites away from them", async () => {
    const { port, signIn, upstream } = await start(undefined, { TRUSTED_PROXIES: "1" });
    const cookie = await signIn();
    const base = `/api/jf/Items/${ITEM}/RemoteSearch/Subtitles`;
    const subtitle = `${base}/${"a".repeat(32)}_srt-ger-1`;
    const from = (ip: string) => ({ ...SAME_ORIGIN, Cookie: cookie, "X-Forwarded-For": ip });

    const crossSite = { ...from("1.1.1.1"), "Sec-Fetch-Site": "cross-site" };
    expect((await call(port, subtitle, { method: "POST", headers: crossSite })).status).toBe(403);
    expect((await call(port, subtitle, { method: "POST", headers: from("1.1.1.1") })).status).toBe(200);
    expect(upstream.at(-1)).toMatchObject({ method: "POST", url: subtitle.replace("/api/jf", "/base") });

    for (let index = 0; index < 39; index += 1) expect((await call(port, `${base}/ger`, { headers: from("1.1.1.1") })).status).toBe(200);
    const blocked = await call(port, `${base}/ger`, { headers: from("1.1.1.1") });
    expect(blocked.status).toBe(429);
    expect(Number(blocked.headers["retry-after"])).toBeGreaterThan(0);
    expect((await call(port, `${base}/ger`, { headers: from("2.2.2.2") })).status).toBe(200);
    expect((await call(port, "/api/jf/UserViews", { headers: from("1.1.1.1") })).status).toBe(200);
  });

  it("does not follow redirects", async () => {
    const { port, signIn, upstream } = await start((_request, response) => {
      response.writeHead(302, { Location: "http://169.254.169.254/" });
      response.end();
    });
    const answer = await call(port, "/api/jf/Items", { headers: { Cookie: await signIn() } });
    expect(answer.status).toBe(502);
    expect(answer.headers).not.toHaveProperty("location");
    expect(upstream).toHaveLength(2);
  });

  it("stops the upstream transfer when the visitor leaves", async () => {
    const upstreamClosed = vi.fn();
    const { port, signIn } = await start((_request, response) => {
      response.on("close", upstreamClosed);
      const chunk = Buffer.alloc(64 * 1024);
      const write = (): void => { while (!response.destroyed && response.write(chunk)); };
      response.on("drain", write);
      write();
    });
    const headers = { Cookie: await signIn() };
    await new Promise<void>((resolve) => {
      const request = httpRequest({ host: "127.0.0.1", port, path: `/api/jf/Videos/${ITEM}/stream`, headers }, (response) => {
        response.once("data", () => { request.destroy(); resolve(); });
      });
      request.on("error", () => undefined);
      request.end();
    });
    await vi.waitFor(() => expect(upstreamClosed).toHaveBeenCalled());
  });

  it("limits request bodies", async () => {
    const { port, signIn, upstream } = await start();
    const headers = { ...SAME_ORIGIN, Cookie: await signIn() };
    const answer = await call(port, "/api/jf/Sessions/Playing", { method: "POST", headers, body: "x".repeat(300_000) }).catch(() => null);
    expect(answer?.status ?? 413).toBe(413);
    expect(upstream).toHaveLength(1);
  });

  it("logs neither queries nor tokens", async () => {
    const { port, signIn, logs } = await start();
    await call(port, "/api/jf/Items?SearchTerm=private", { headers: { Cookie: await signIn() } });
    await vi.waitFor(() => expect(logs.filter(({ message }) => message === "request")).toHaveLength(2));
    expect(JSON.stringify(logs)).not.toMatch(new RegExp(`private|${TOKEN}`));
  });
});

describe("pages", () => {
  it("serves the build with suitable caching and falls back to the app", async () => {
    const root = await mkdtemp(join(tmpdir(), "maggi-stream-"));
    await mkdir(join(root, "assets"));
    await writeFile(join(root, "index.html"), "<title>app</title>");
    await writeFile(join(root, "assets", "main-abc123.js"), "1");
    const { port } = await start(undefined, { WEB_ROOT: root });
    await rm(root, { recursive: true });

    const page = await call(port, "/item/42");
    expect(page).toMatchObject({ status: 200, body: "<title>app</title>" });
    expect(page.headers["cache-control"]).toBe("no-cache");
    expect(page.headers["content-security-policy"]).toContain("worker-src 'self' blob:");
    expect(page.headers["strict-transport-security"]).toBeDefined();
    expect((await call(port, "/", { headers: { "If-None-Match": String(page.headers.etag) } })).status).toBe(304);
    expect((await call(port, "/assets/main-abc123.js")).headers["cache-control"]).toContain("immutable");
    for (const path of ["/assets/missing.js", "/../package.json", "/%2e%2e/package.json", "/assets/../../package.json"]) {
      expect((await call(port, path)).status).toBe(404);
    }
  });

  it("answers health checks and unknown API routes", async () => {
    const { port } = await start();
    expect((await call(port, "/healthz")).status).toBe(200);
    expect((await call(port, "/api/nothing")).status).toBe(404);
  });

  it("names the Jellyfin server and survives its absence", async () => {
    const { port } = await start((_request, response) => response.end('{"ServerName":"Living room"}'));
    expect(JSON.parse((await call(port, "/api/config")).body)).toEqual({ productName: "maggi-stream", serverName: "Living room" });
    await harness.close();
    const offline = await start(undefined, { JELLYFIN_URL: "http://127.0.0.1:1" });
    expect(JSON.parse((await call(offline.port, "/api/config")).body)).toEqual({ productName: "maggi-stream", serverName: "Jellyfin" });
    expect((await signInAs(offline.port)).status).toBe(502);
  });
});
