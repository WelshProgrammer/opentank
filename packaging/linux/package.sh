#!/bin/sh
# Builds and packages the Linux release into dist/: a tar.gz with its install script, and a deb.
# The binary is linked against glibc 2.28 with cargo-zigbuild, so it starts on distributions
# back to Debian 10, RHEL 8 and Ubuntu 18.10. Needs cargo-zigbuild and zig on the PATH, SDL's
# build dependencies and dpkg-deb.
#
# usage: packaging/linux/package.sh <version>
set -eu

version=${1:?usage: package.sh <version>}

GLIBC=2.28
TARGET=x86_64-unknown-linux-gnu
MAINTAINER="WelshProgrammer <welshprogrammer@thecodecache.net>"

# The icon sizes the hicolor theme has folders for.
ICONS="16x16 24x24 32x32 48x48 64x64 256x256"

root=$(cd "$(dirname "$0")/../.." && pwd)
binary=${CARGO_TARGET_DIR:-$root/target}/$TARGET/release/opentank
dist=$root/dist
name=opentank-$version-linux-x86_64

# zig's compiler looks in neither the system's include folders nor its multiarch library folder,
# and SDL's build drops every backend it cannot find there.
multiarch=$(gcc -print-multiarch)
(
    cd "$root"
    OPENTANK_VERSION=$version \
        CFLAGS="-idirafter /usr/include -idirafter /usr/include/$multiarch" \
        CMAKE_LIBRARY_PATH=/usr/lib/$multiarch \
        cargo zigbuild --release --locked --target "$TARGET.$GLIBC"
)

built=$("$binary" --version)
if [ "$built" != "opentank $version" ]; then
    echo "the binary built is '$built', and the release is $version" >&2
    exit 1
fi
needs=$(objdump -T "$binary" | grep -o 'GLIBC_[0-9.]*' | sort -V | tail -1)
if [ "$needs" != "$(printf '%s\n' "$needs" "GLIBC_$GLIBC" | sort -V | head -1)" ]; then
    echo "the binary needs $needs, and the release promises glibc $GLIBC" >&2
    exit 1
fi
"$root/scripts/check-backends.sh" "$binary"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$dist"

stage=$work/$name
install -D -m 755 "$binary" "$stage/opentank"
install -D -m 755 "$root/packaging/linux/install.sh" "$stage/install.sh"
install -D -m 644 "$root/packaging/linux/opentank.desktop" "$stage/opentank.desktop"
for file in MANUAL.md LICENSE CREDITS.md; do
    install -D -m 644 "$root/$file" "$stage/$file"
done
for icon in "$root"/res/icons/OTNK-*.png; do
    install -D -m 644 "$icon" "$stage/icons/${icon##*/}"
done
tar --create --gzip --owner=0 --group=0 --numeric-owner --file "$dist/$name.tar.gz" --directory "$work" "$name"

# A Debian version sorts 1.0.0~rc1 before 1.0.0, and 1.0.0-rc1 after it.
deb=$work/deb
install -D -m 755 "$binary" "$deb/usr/bin/opentank"
install -D -m 644 "$root/packaging/linux/opentank.desktop" "$deb/usr/share/applications/opentank.desktop"
for size in $ICONS; do
    install -D -m 644 "$root/res/icons/OTNK-$size.png" "$deb/usr/share/icons/hicolor/$size/apps/opentank.png"
done
install -D -m 644 "$root/packaging/linux/copyright" "$deb/usr/share/doc/opentank/copyright"
install -D -m 644 "$root/MANUAL.md" "$deb/usr/share/doc/opentank/MANUAL.md"
install -D -m 644 "$root/CREDITS.md" "$deb/usr/share/doc/opentank/CREDITS.md"
mkdir "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<CONTROL
Package: opentank
Version: $(printf '%s' "$version" | tr - '~')
Architecture: amd64
Maintainer: $MAINTAINER
Installed-Size: $(du --summarize --block-size=1024 "$deb/usr" | cut -f1)
Depends: libc6 (>= $GLIBC)
Recommends: libxkbcommon0, libdecor-0-0, ffmpeg
Section: games
Priority: optional
Description: A modern engine for Tanktics
 opentank plays Tanktics from the player's own copy of the game's CD.
 The first start asks where that copy is.
CONTROL
# xz by name: a newer dpkg-deb packs with zstd, which the dpkg of Debian 10 and 11 cannot read.
dpkg-deb -Zxz --root-owner-group --build "$deb" "$dist/$name.deb" > /dev/null

ls -l "$dist"
