#!/bin/sh
# Installs opentank from the folder this script is in: for the current user by default, or
# under PREFIX (as PREFIX=/usr/local) for every user. --uninstall removes what it installs.
# The game's data folder, with the player's settings and saves, is never touched.
set -eu

usage="usage: [PREFIX=/usr/local] $0 [--uninstall]"
uninstall=false
case "${1:-}" in
    "") ;;
    --uninstall) uninstall=true ;;
    -h | --help)
        echo "$usage"
        exit 0
        ;;
    *)
        echo "$usage" >&2
        exit 2
        ;;
esac

here=$(cd "$(dirname "$0")" && pwd)
if [ -n "${PREFIX:-}" ]; then
    bin=$PREFIX/bin
    share=$PREFIX/share
else
    : "${HOME:?HOME is not set}"
    bin=$HOME/.local/bin
    share=${XDG_DATA_HOME:-$HOME/.local/share}
fi
applications=$share/applications
icons=$share/icons/hicolor

refresh() {
    if command -v update-desktop-database > /dev/null 2>&1; then
        update-desktop-database -q "$applications" 2> /dev/null || :
    fi
    if [ -n "${PREFIX:-}" ] && command -v gtk-update-icon-cache > /dev/null 2>&1; then
        gtk-update-icon-cache -q -t "$icons" 2> /dev/null || :
    fi
}

if $uninstall; then
    rm -f "$bin/opentank" "$applications/opentank.desktop"
    for icon in "$icons"/*/apps/opentank.png; do
        if [ -f "$icon" ]; then
            rm -f "$icon"
        fi
    done
    refresh
    echo "opentank is uninstalled. The game's data folder, with your settings and saves, is kept."
    exit 0
fi

mkdir -p "$bin" "$applications"
cp "$here/opentank" "$bin/opentank"
chmod 755 "$bin/opentank"

for png in "$here"/icons/OTNK-*.png; do
    [ -f "$png" ] || continue
    size=${png##*/OTNK-}
    size=${size%.png}
    mkdir -p "$icons/$size/apps"
    cp "$png" "$icons/$size/apps/opentank.png"
    chmod 644 "$icons/$size/apps/opentank.png"
done

# The desktop file names the program by its full path, since ~/.local/bin is not on every
# desktop's path. A path the desktop file would need escapes for keeps the bare name.
case "$bin" in
    *[\"\`\$\\%]*) exec_line="Exec=opentank" ;;
    *) exec_line="Exec=\"$bin/opentank\"" ;;
esac
while IFS= read -r line; do
    case "$line" in
        Exec=*) printf '%s\n' "$exec_line" ;;
        *) printf '%s\n' "$line" ;;
    esac
done < "$here/opentank.desktop" > "$applications/opentank.desktop"
chmod 644 "$applications/opentank.desktop"
refresh

echo "opentank is installed in $bin, with a launcher entry in $applications."
case ":${PATH:-}:" in
    *":$bin:"*) ;;
    *) echo "$bin is not on your PATH, so a terminal needs the full path to run opentank." ;;
esac
