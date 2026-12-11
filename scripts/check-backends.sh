#!/bin/sh
# Fails unless the Linux binary given names the libraries SDL loads at run time for sound, for
# the window and for devices. Each name is in the binary only when SDL's build found that
# backend's headers: it builds without one it cannot find and says nothing, and the game then
# starts with no sound or no window.
set -eu

binary=${1:?usage: check-backends.sh <binary>}
missing=
for library in libasound.so.2 libpulse.so.0 libpipewire-0.3.so.0 libX11.so.6 libwayland-client.so.0 libudev.so.1; do
    grep -q -a -F "$library" "$binary" || missing="$missing $library"
done
if [ -n "$missing" ]; then
    echo "$binary was built without:$missing" >&2
    exit 1
fi
