# Architecture

maggi-stream is a Jellyfin player with live picture enhancement. All enhancement
runs on the viewer's GPU during playback. The server never re-encodes a library
and never stores enhanced files.

## Parts

| Path | What it is |
|---|---|
| `packages/core` | Types, presets and settings table, Jellyfin client on top of a `Transport` |
| `packages/player` | `PlayerBackend` for the web: `<video>`, hls.js and the WebGPU pipeline |
| `apps/web` | React UI, used by the website and the full desktop app |
| `apps/server` | Node server: static files, sign-in, proxy to one configured Jellyfin server |
| `apps/desktop` | Tauri shell around `apps/web`, plays through mpv |
| `apps/lite` | Native Rust app without a webview, for minimal memory use |
| `crates/mpv` | Starts and controls mpv, maps picture settings to mpv filters and shaders |
| `crates/jellyfin` | Jellyfin client and credential storage for the Rust apps |
| `tools/mock-jellyfin` | Fake Jellyfin server for development and tests |

## Sign-in and tokens (web)

1. The operator sets `JELLYFIN_URL` and `SESSION_SECRET`. Visitors cannot choose a server.
2. `POST /api/session` sends the credentials to Jellyfin `/Users/AuthenticateByName`.
3. The Jellyfin token is sealed with AES-256-GCM into an `HttpOnly`, `Secure`,
   `SameSite=Strict` cookie. JavaScript never sees it.
4. `/api/jf/*` forwards an allowlist of Jellyfin paths and adds the token as a header.
   Tokens in HLS playlists coming from Jellyfin are removed before they reach the browser.

| Route | Purpose |
|---|---|
| `GET /api/config` | `{ "productName": string, "serverName": string }` |
| `GET /api/session` | `{ "user": { "id", "name", "avatarTag" } \| null }` |
| `POST /api/session` | `{ "username", "password" }` in, `{ "user" }` out |
| `DELETE /api/session` | Signs out, also at Jellyfin |
| `* /api/jf/<path>` | Allowlisted proxy, supports `Range` and streams bodies |
| `GET /healthz` | Liveness |

Errors are JSON: `{ "error": { "code": ApiError["code"], "message": string } }`.

## Picture settings

`ENHANCE_CONTROLS` in `packages/core/src/enhance.ts` describes every setting once.
UI, validation, WebGPU and mpv follow that table. Adding a setting starts there.

The picture format (`fit`, `aspect`, `zoom`) belongs to the film. Presets do not
contain it, and it works with both engines. `framePicture` in
`packages/core/src/framing.ts` decides where the picture is. The `<video>`
element gets that place through its position and size only, and the custom
pipeline processes just the part that is on screen.

mpv places the picture itself, `crates/mpv/src/enhance/framing.rs` translates the
settings to its options. Its shaders only see the part that is on screen, so
`shaders/common.glsl` finds out where that part lies in the film. While edges are
cut off, subtitles that belong to the picture move to the edge of the window.

On the web, RTX Video is applied by the browser and the driver to a plain
`<video>` element. A site can neither enable nor detect it, and it cannot be
combined with the custom pipeline. On the desktop, mpv can run both in sequence.

## Two desktop editions

- `apps/desktop`, the standard edition: full UI and features come first, normal memory use.
- `apps/lite`, the low memory edition: no webview, small mpv caches, built around minimal memory use.

Both are published as separate downloads in the GitHub releases.
