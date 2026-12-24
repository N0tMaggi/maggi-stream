#!/usr/bin/env bash
# Puts the source of the current commit into release/, and the files for Arch Linux
# with the checksum of exactly that source.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(node -p 'require("./package.json").version')
source=maggi-stream-$version-source.tar.gz
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p release

git archive --format=tar --prefix="maggi-stream-$version/" HEAD | gzip -n > "release/$source"
checksum=$(sha256sum "release/$source" | cut -d ' ' -f 1)

cp -r packaging/arch "$stage/maggi-stream-$version-arch"
for recipe in "$stage"/*/*/PKGBUILD; do
    sed -i "s/^sha256sums=.*/sha256sums=($checksum)/" "$recipe"
    grep -qx "sha256sums=($checksum)" "$recipe"
done
tar -C "$stage" --owner=0 --group=0 --sort=name -czf "release/maggi-stream-$version-arch.tar.gz" "maggi-stream-$version-arch"
