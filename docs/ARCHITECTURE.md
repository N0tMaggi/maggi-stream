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
| `crates/captions` | Subtitles from the sound of a film, only in the standard Windows app |
| `crates/media-keys` | Media keys and the media controls of Windows, for both desktop editions |
| `crates/pop-out` | Small window for the film that stays in front, for both desktop editions on Windows |
| `crates/preload` | Stores the next episodes of a series before they are played, for both desktop editions |
| `crates/together` | Watches in step with others in the SyncPlay groups of Jellyfin, for both desktop editions |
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

## Episodes that load early

`crates/preload` keeps original files in `episodes` in the local data folder of the app,
with a list of them in `index.json`. One thread loads one file after the other:

1. The app tells it which title is on screen. It looks up what follows, also in the next
   season, and removes what has been watched since it was loaded.
2. The app passes on every state of mpv. Loading pauses while the buffer of the film on
   screen is short, and goes on once it is long enough or mpv reports it as full.
3. A lost connection continues with a range request. A file whose version or size on the
   server has changed starts from the beginning.
4. When playback of a direct source starts, the app asks for the file and hands its path
   to mpv instead of the address. Everything else, such as progress reports, stays the same.

The page only learns which episodes are there, never where. Files are not encrypted and
stay after signing out, until somebody deletes them in the settings.

## A window of its own

`crates/pop-out` opens a small window that stays in front, and moves the native window mpv
draws into over to it with `SetParent`. mpv does not notice, so nothing loads again. The
window belongs to the main thread of the app. It only reports what is done in it, and the
app decides, so progress still reaches the server the usual way. Its controls are a second,
transparent window above the film, because nothing can be drawn over mpv in the same one.
A locked window is layered and transparent for Windows, which then gives the mouse to the
program below. The hotkey that unlocks it exists only while the window is open. The window
is moved by its own code and not by Windows, which at times held it still until the button
was up when another program was active before.

In the standard app `PlayerLayer` keeps the player outside of the routes. While the film
has its own window, the player stays in the page but hidden. The address `/play/:id`
always brings the film back. In Lite, `App::film_here` says whether the film fills the
main window.

## Watching together

`crates/together` is a member of a SyncPlay group on the Jellyfin server. The server decides
what the group does and sends orders with a time. The crate moves the film of the app at that
moment. What somebody does in the app goes to the group as a request and comes back as an
order for everybody, so the apps do not move the film of a group themselves.

- **Threads:** only while the app is in a group. One decides, one listens to the web socket,
  one sends, and one compares the clock with that of the server. The deciding part
  (`group.rs`, `player.rs`) has no threads and no clock, so the tests run it in simulated time.
- **In step:** differences above 40 ms are made up with up to 5 % more or less speed, large
  ones with a jump.
- **Lost connection:** the app joins again by itself. Until then its film can be used alone.
- **Silent server:** Jellyfin does not tell when it refuses a title because somebody in the
  group may not see it. The crate notices by waiting for the answer.
- **Proxy:** the web socket does not use a proxy from the environment, the other requests do.

`tools/mock-jellyfin` has the same groups, can shift its clock, delay messages and cut
connections, and brings a simulated viewer: `npm run together -w @maggi-stream/mock-jellyfin --
--help`. The tests at the top of `crates/together/src/testing/mock.rs` run against it.

## Subtitles from sound

`crates/captions` makes subtitles on the PC. While they are on, the app runs a second
time as a helper process (`--captions-worker`) with low priority:

1. A second mpv without picture reads the original file from Jellyfin and writes the
   sound into a named pipe. For films with a center channel it is only that one, because
   it holds the dialogue. Never the converted stream: a second one costs the server much.
2. Silero VAD finds speech, `phrases.rs` puts it together to phrases of up to 8 seconds.
3. Canary writes down or translates each phrase. When the file does not name the
   language, a small model tells German from English.
4. `cues.rs` splits the text into subtitles. Canary gives no times, so they are spread
   over the stretches in which somebody speaks.

The helper works up to 5 minutes ahead of the film and starts over at the new place after
a jump. Its job comes over standard input, because it contains the token. `host.rs` in
the app collects the answers, writes an SRT file and lets mpv read it again. Finished
subtitles stay in the local data folder of the app, for the last 300 films.

The model files are named with revision and checksum in `model.rs`. A new model needs new
values there, and an entry in `THIRD_PARTY.md`. The engine is compiled from source with
CMake, `.cargo/config.toml` sets AVX2 as its baseline.

The test with a real film needs the model and is left out without these variables:

```powershell
$env:MAGGI_CAPTIONS_MODEL = "folder with the model files"
$env:MAGGI_CAPTIONS_FILM = "film with English speech, at least 7 minutes"
cargo test -p maggi-captions --test film -- --nocapture
```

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

## Linux

Both editions are X11 programs, on Wayland desktops they run through XWayland. Only X11
lets the window of mpv sit inside a window of the app. `crates/mpv` uses the mpv of the
system, 0.37 or newer: the one in `MAGGI_MPV`, then `/usr/bin` and `/usr/local/bin`, then
`PATH`. It asks that mpv for its options and leaves out newer ones that are not needed. If
one that protects the user is missing, it refuses to start.

- mpv inherits one end of a pair of sockets as its control connection. There is no socket
  file, and mpv ends with the app, even after a crash.
- The video is drawn with Vulkan, otherwise with OpenGL, and without a graphics driver on
  the CPU. The first film finds out which one works.
- A film that Jellyfin has to convert arrives as TS, not as MP4 like on Windows. With
  FFmpeg 6.1, as in Ubuntu 24.04, mpv cannot start or seek inside a playlist of MP4 files.
- The mpv of Ubuntu 24.04 and 26.04 can report the end of a converted film right after a
  jump back. `maggi-mpv` notices that such an end is impossible and repeats the jump.
- RTX Video and HDR do not exist there.
- The app asks the desktop over D-Bus to keep the screen on while a film runs.

X11 does not blend windows inside a window. In the standard edition the X server therefore
draws video and page into memory (XComposite), and
`apps/desktop/src-tauri/src/surface/linux` puts them together in a third window on a thread
of its own. For the desktop everything is one window, so it moves and resizes as one. This
needs no compositor. Without one the picture may tear, because nothing waits for the screen.
While no film is open, none of this exists.

`tools/try-linux.ts` uses the built app like a person would. The `Linux` workflow runs it.

Lite draws its pages itself. What a system has to offer lies behind the same names in
`src/gfx/{windows,linux}` (shapes, text, pictures) and `src/ui/{windows,linux}` (window,
text fields, layers above the film), so pages and player know no system. On Linux it is
an X11 client without a toolkit and runs through XWayland on Wayland: its own small
rasteriser draws into memory, `cosmic-text` lays out the text with the built-in font
Inter, and fontconfig finds a font of the system for everything Inter cannot write.
X11 blends only windows of the screen, not children, so each group of controls over the
film is a small window of its own that follows the main window. Without a compositor it
gets the outline of its content.

`crates/jellyfin` stores the sign-in in the Credential Manager of Windows. On Linux it goes
into the Secret Service (GNOME Keyring, KWallet) if there is one and it is unlocked.
Otherwise the token lies unencrypted in `$XDG_DATA_HOME`, readable for the user only.
`tools/try-lite-linux.sh` uses the Linux version of Lite like a person would.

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
page. So does every copy on Linux, where a new package is installed by hand.

This is as trustworthy as downloading the setup from the release page by hand, not
more: the checksum comes from the same release, and the files are not signed. It
protects against damaged downloads, not against a release made by somebody else.

The setup of Lite puts the old files back if it cannot replace them all. The setup of
the standard edition is made by Tauri and overwrites them in place. If that fails half
way, running the setup again repairs it.
