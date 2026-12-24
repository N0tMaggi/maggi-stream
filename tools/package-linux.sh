#!/usr/bin/env bash
# Collects .deb, .rpm and .tar.gz of both apps in release/.
#
# Run it after `tauri build --no-bundle` and `cargo build --release -p maggi-stream-lite`.
# Needs nfpm (https://nfpm.goreleaser.com) and node.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(node -p 'require("./package.json").version')
STAGE=$(mktemp -d)
export VERSION STAGE
trap 'rm -rf "$STAGE"' EXIT
mkdir -p release

archive=$STAGE/maggi-stream-$VERSION
for app in maggi-stream maggi-stream-lite; do
    program=target/release/$app
    packaging/linux/stage.sh "$app" "$program" "$STAGE/$app"
    packaging/linux/stage.sh "$app" "$program" "$archive"
    for format in deb rpm; do
        nfpm package --config "packaging/linux/$app.yaml" --packager "$format" \
            --target "release/$app-$VERSION-linux-x64.$format"
    done
done
install -m644 packaging/linux/README.txt "$archive/"
tar -C "$STAGE" --owner=0 --group=0 --sort=name -czf "release/maggi-stream-$VERSION-linux-x64.tar.gz" "maggi-stream-$VERSION"
ls -l release
