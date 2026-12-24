maggi-stream for Linux (x86_64)

Install these with your package manager first:

  both apps          mpv 0.37 or newer, D-Bus, OpenSSL 3, CA certificates,
                     xdg-utils, glibc 2.39 or newer
  maggi-stream       GTK 3, WebKitGTK for the 4.1 API (libwebkit2gtk-4.1)
  maggi-stream-lite  fontconfig, libxkbcommon, the Compose files of libX11

On a Wayland desktop you also need XWayland. For fast playback you need the Vulkan
driver of your graphics card, with Mesa it is often a package of its own.

Start an app from this folder with bin/maggi-stream or bin/maggi-stream-lite.

To install both for your user, with entries in the menu:

  cp -r bin share ~/.local/

~/.local/bin has to be in your PATH, otherwise the menu does not find the apps.
If mpv is in an unusual place, set MAGGI_MPV to its full path.
