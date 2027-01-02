<img src="apps/web/public/brand/maggi-logo-outline.webp" alt="" width="96">

# maggi-stream

Watch your Jellyfin library with live upscaling, sharpening and film grain,
rendered on the viewer's own GPU. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

Every picture setting is explained in
[docs/PICTURE_SETTINGS.md](docs/PICTURE_SETTINGS.md)
([Deutsch](docs/PICTURE_SETTINGS.de.md)) and in the player itself.

The interface is available in English and German.

For Windows there are two editions, each as an installer and as a portable ZIP:

- **maggi-stream**, with everything.
- **maggi-stream Lite**, a small native app for PCs with little memory. It has the
  same picture settings, but no own presets, no picture per title and no search
  for subtitles.

The PC apps ask GitHub at most once a day whether there is a newer release. You can
switch this off in the settings. An installed app can update itself, but only when
you click "Update now". A portable copy opens the download page instead.

## Subtitles from sound

The standard app on Windows can write German and English subtitles itself, from films in
German or English. Pick "German (AI)" or "English (AI)" in the subtitle menu. The first
time, the app asks before it downloads a language model (1.1 GB). After that, everything
happens on the processor of your PC, a few minutes ahead of the film. It needs a
processor with AVX2, like most PCs since 2015. The subtitles contain mistakes,
above all with loud music and many voices at once.

## Media keys

On Windows the media keys of keyboards and headsets work in both editions, also while
another window is in front: play, pause, next episode, and previous. The key for the
previous title starts the film again, or goes to the episode before in the first ten seconds.

## A window of its own

On Windows, both editions can move the film into a small window that stays in front of
everything else, while you go on browsing. Press **O** in the player, or use the button next to
full screen. The film goes on without loading again.

- Drag the window anywhere, and pull at its edges to change its size. It keeps the shape
  of the film, and its place for the next time.
- The controls appear under the pointer. The keys of the player work too, after a click
  on the window: Space, the arrows, J, K, L, M and N.
- The lock in the top right corner lets the mouse through to whatever is below, so that you
  cannot click into the film by accident while you play a game. **Ctrl+Alt+O** locks and
  unlocks the window, also from within the game. It stays locked for the next time.
- **O**, Escape, a double click or the button in the top left corner bring the film back.
  So does playing any title in the app.
- The next episode starts in the same window.

Games in exclusive full screen cover the window. Borderless full screen usually does not.

## The next episode

Shortly before an episode ends, a button in the corner goes straight to the next one, so you
can skip the credits. At the end the next one starts by itself after a few seconds.
You can turn that off under **Settings > Playback**.

## Watch together

In both PC editions you can watch a film in step with others, each on their own device. Press
**G** in the player or click **Watch together**, create a group, and the others join it there.
Jellyfin calls this SyncPlay, so somebody can also be in the group with the normal Jellyfin
website or app.

- Play, pause, jumps and the next episode apply to everybody. While somebody is still loading,
  the others wait, or start anyway.
- Volume, subtitles, audio track and picture settings stay your own.
- Whoever closes the player stays in the group without holding up the others, and can watch
  again at any time.
- Everybody needs an account on the same Jellyfin server, with access to the film. Whether
  somebody may create or join groups is set for each user in the dashboard of Jellyfin.

## Episodes that load early

For slow or shaky connections, both editions can store the next one to three episodes on
your PC while you watch. Turn it on under **Settings > Playback > Load the next episodes
early**. On the page of a series, **Load season** stores a whole season, for example
overnight while the app stays open.

- A stored episode starts at once and does not stop to buffer. The picture is enhanced
  live, as always.
- The episode on screen comes first: when its buffer runs low, loading pauses.
- Watched episodes are deleted by themselves. You choose how much space is used (20 GB
  unless you change it), and at least 5 GB of the disk stay free.
- Only original files are stored. With a quality limit in the settings the next episodes
  are not loaded early, but a season you load yourself is, and it plays in full quality.
- Signing in and browsing still need the server.

## Linux

Both editions also run on Linux (x86_64), with mpv 0.37 or newer from your distribution.
The files are on the page of the
[latest release](https://github.com/N0tMaggi/maggi-stream/releases/latest). Run the
commands in the folder of the download. For the Lite edition write `maggi-stream-lite`
in place of `maggi-stream`. `sha256sum --check --ignore-missing SHA256SUMS.txt` tells you
whether a download is complete and unchanged.

**NixOS and Nix** (with flakes):

```sh
nix run github:N0tMaggi/maggi-stream                              # try it
nix run github:N0tMaggi/maggi-stream#maggi-stream-lite
nix profile install github:N0tMaggi/maggi-stream#maggi-stream     # keep it
```

In a NixOS configuration add the flake as an input and
`inputs.maggi-stream.packages.x86_64-linux.maggi-stream` to `environment.systemPackages`.
On other systems than NixOS, start it through
[nixGL](https://github.com/nix-community/nixGL) so that it finds the graphics driver.

**Ubuntu 24.04 or newer, Debian 13 or newer** (`.deb`):

```sh
sudo apt install ./maggi-stream-[0-9]*-linux-x64.deb
```

**Fedora** (`.rpm`):

```sh
sudo dnf install ./maggi-stream-[0-9]*-linux-x64.rpm
```

Fedora ships its media libraries without some patented codecs. If a film does not
play, install the full FFmpeg from [RPM Fusion](https://rpmfusion.org/Howto/Multimedia).

**Arch Linux** (`-arch.tar.gz`, builds from the source of the release):

```sh
sudo pacman -S --needed base-devel
tar -xzf maggi-stream-*-arch.tar.gz
cd maggi-stream-*-arch/maggi-stream
makepkg -si
```

**Everything else:** `-linux-x64.tar.gz` contains both editions and a `README.txt` that lists
what has to be installed.

What to know:

- Both are X11 programs. On Wayland desktops they run through XWayland.
- Upscaling works with the graphics driver of AMD, Intel and NVIDIA, best with Vulkan.
  RTX Video Super Resolution and RTX HDR only exist on Windows.
- The app tells you about new versions. Install them the same way as the first one.
- Nix, Arch and the downloads need access to this repository, so for others they only
  work once it is public.

## License

[Apache License 2.0](LICENSE). You may use, change and share maggi-stream, also
commercially. If you pass it or parts of it on, keep the [LICENSE](LICENSE) and the
[NOTICE](NOTICE), which credits Maggi and this project, and say what you changed.

The software it uses has its own licenses, see [THIRD_PARTY.md](THIRD_PARTY.md).
