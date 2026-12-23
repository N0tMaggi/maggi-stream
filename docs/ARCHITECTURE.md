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
| `crates/updates` | Finds, downloads and starts updates, for both desktop editions |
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
| `GET /api/session` | `{ "user": { "id", "name", "avatarTag", "canManageSubtitles" } \| null }` |
| `POST /api/session` | `{ "username", "password" }` in, `{ "user" }` out |
| `DELETE /api/session` | Signs out, also at Jellyfin |
| `* /api/jf/<path>` | Allowlisted proxy, supports `Range` and streams bodies |
| `GET /healthz` | Liveness |

Errors are JSON: `{ "error": { "code": ApiError["code"], "message": string } }`.
The UI shows its own text for the code, `message` is for logs.

## Subtitles from providers

Jellyfin searches and downloads through the providers installed in it, such as the
OpenSubtitles plugin. maggi-stream never sees the account at the provider. Jellyfin
answers a failed search with an empty list and a failed download with success, so
only a new track in the playback info proves that a download worked.

## Picture settings

`ENHANCE_CONTROLS` in `packages/core/src/enhance.ts` describes every setting once.
UI, validation, WebGPU and mpv follow that table. Adding a setting starts there.
`pictureTexts(language)` in `enhance-text.ts` returns every name and explanation.
`node tools/picture-docs.ts` writes `PICTURE_SETTINGS.md` and `PICTURE_SETTINGS.de.md` from it.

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

## Languages

The UI speaks English and German. `apps/web/src/i18n/en.ts` decides which texts exist,
`de.ts` has to match it, so a missing or extra text is a type error.
To add a text, put it into both files and read it with `const { t } = useLocale()`.
Texts with values are functions, never joined parts of a sentence.
`format` from the same hook writes numbers, sizes, durations and language names.
`hardcoded.test.ts` fails when a component contains visible text of its own.

Servers, players and Rust know no languages. They report stable codes such as
`PlaybackProblem`, `PipelineProblem` or `address-no-answer`, and the UI has a text for each.

## Two desktop editions

- `apps/desktop`, the standard edition: full UI and features come first, normal memory use.
- `apps/lite`, the low memory edition: no webview, small mpv caches, built around minimal memory use.

Both are published as separate downloads in the GitHub releases.

## New versions

`crates/updates` asks the GitHub API for the latest release a few seconds after
the start, at most once a day. The request contains only the name and version of
the app. Failures stay silent, except after a check by hand.

Nothing is downloaded or installed without a click. After it, an installed copy

1. downloads the setup and `SHA256SUMS.txt` of that release into a new folder in its
   local data. Both addresses are built from the checked version, never taken from an
   answer. Only HTTPS and the one storage host GitHub redirects to are accepted.
2. compares the checksum and keeps the file locked against changes until the setup runs.
3. starts the setup and closes. The setup replaces the files and starts the app again.

A version that is not newer is refused, and an update never interrupts a film. A copy
that was not installed by the setup, such as the portable one, only opens the release
page.

This is as trustworthy as downloading the setup from the release page by hand, not
more: the checksum comes from the same release, and the files are not signed. It
protects against damaged downloads, not against a release made by somebody else.

The setup of Lite puts the old files back if it cannot replace them all. The setup of
the standard edition is made by Tauri and overwrites them in place. If that fails half
way, running the setup again repairs it.
