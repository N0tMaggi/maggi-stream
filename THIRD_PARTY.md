# Third-party software

The desktop apps ship the software below as separate programs. It is not linked
into maggi-stream; both talk over a named pipe.

## mpv

- Project: https://mpv.io, source: https://github.com/mpv-player/mpv
- Build: https://github.com/zhongfly/mpv-winbuild, release `2026-12-23-af4a2cd749`,
  file `mpv-x86_64-20261223-git-af4a2cd749.7z`, unmodified `mpv.exe`
- License: GNU General Public License, version 2 or later. The build also
  contains FFmpeg, libplacebo and other libraries under GPL compatible licenses,
  among them parts under version 3, so the binary as a whole falls under
  GPL version 3: https://www.gnu.org/licenses/gpl-3.0.html

The source of this exact version is commit `af4a2cd749` of mpv. The scripts and
versions of all libraries in the build are in the repository of the build.
Anyone who passes on the installer must keep this notice and the offer of source.
