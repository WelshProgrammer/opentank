#!/bin/sh
# Builds the macOS package on a Mac, for the package-macos job: the release binary inside
# opentank.app, with its Info.plist and its icon made with iconutil, packed with the
# documents as dist/opentank-<version>-macos-<arch>.tar.gz.
#
# usage: scripts/package-macos.sh <version>
set -eu

version=${1:?usage: package-macos.sh <version>}
name=opentank-$version-macos-$(uname -m)
app=dist/$name/opentank.app
cargo_version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)

OPENTANK_VERSION=$version cargo build --release --locked
built=$(target/release/opentank --version)
if [ "$built" != "opentank $version" ]; then
    echo "the binary built is '$built', and the release is $version" >&2
    exit 1
fi
rm -rf "dist/$name"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/opentank "$app/Contents/MacOS/opentank"
sed "s/@VERSION@/$cargo_version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"

iconset=$(mktemp -d)/opentank.iconset
mkdir -p "$iconset"
for pair in 16x16:16x16 32x32:16x16@2x 32x32:32x32 64x64:32x32@2x 256x256:256x256; do
    cp "res/icons/OTNK-${pair%%:*}.png" "$iconset/icon_${pair#*:}.png"
done
iconutil -c icns -o "$app/Contents/Resources/opentank.icns" "$iconset"
codesign --force --sign - "$app"

cp MANUAL.md LICENSE CREDITS.md "dist/$name/"
tar -C dist -czf "dist/$name.tar.gz" "$name"
