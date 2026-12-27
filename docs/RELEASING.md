# Releasing

1. `node tools/version.ts set 1.2.3`, then `cargo check` to update `Cargo.lock`.
2. Commit, then `git tag v1.2.3` and `git push origin main v1.2.3`.

The `Release` workflow runs all checks, builds on clean machines and publishes the
release: for both the standard and the Lite edition an installer and a portable ZIP
for Windows and a `.deb` and `.rpm` for Linux, one `.tar.gz` with both for other Linux
systems, the source, the files for Arch Linux, and one `SHA256SUMS.txt` for all of them.
If a check fails or the tag does not match the version, nothing is published.
Starting the workflow by hand builds the same files without publishing them.

Installed apps update themselves from these files. The names of the setups and of
`SHA256SUMS.txt`, and what the setups do with the arguments in
`crates/updates/src/windows/installed.rs`, therefore have to stay the same.

`tools/build-windows.ps1` builds the same Windows files on your own PC, without its paths
in them. Test with those first, a run of the workflow takes much longer. Only Linux and
trying out the installers need the workflow.

The files are not signed, so Windows SmartScreen warns on the first start.

## Linux

`.github/workflows/packages.yml` builds on Ubuntu 24.04, the oldest supported system, and
installs, starts and removes the same files on Ubuntu, Debian and Fedora. The names of the
needed packages are in `packaging/linux/*.yaml`.

Nix and Arch build from source, the workflow tries that too:

- Nix users get what is on the default branch or in a tag, there is nothing to publish.
  `nix flake update` brings newer libraries. It needs a Rust that is at least as new as
  `rust-version` in `Cargo.toml`. There is no checksum to update by hand.
- `packaging/arch` builds from `maggi-stream-<version>-source.tar.gz` of the release, which
  others can only download while the repository is public. `tools/package-source.sh`
  makes this file from the tag and puts the `PKGBUILD`s with its checksum into
  `maggi-stream-<version>-arch.tar.gz`. The checksum in the repository fits nothing on
  purpose, so nobody builds from an unchecked download.

The container images, actions, nfpm and Nix are pinned with a checksum. Renew them now
and then.
