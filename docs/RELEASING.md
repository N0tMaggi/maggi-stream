# Releasing

1. `node tools/version.ts set 1.2.3`, then `cargo check` to update `Cargo.lock`.
2. Commit, then `git tag v1.2.3` and `git push origin main v1.2.3`.

The `Release` workflow runs all checks, builds on a clean Windows machine and
publishes the release: an installer and a portable ZIP for both the standard and
the Lite edition, and `SHA256SUMS.txt`.
If a check fails or the tag does not match the version, nothing is published.
Starting the workflow by hand builds the same files without publishing them.

Installed apps update themselves from these files. The names of the setups and of
`SHA256SUMS.txt`, and what the setups do with the arguments in
`crates/updates/src/edition.rs`, therefore have to stay the same.

The files are not signed, so Windows SmartScreen warns on the first start.
