#!/bin/sh
# Prints the version a package is built as: the tag without its "v" in a tag's workflow run,
# and the workspace's version with -dev.<commit> after it in any other.
set -eu

cd "$(dirname "$0")/.."
if [ "${GITHUB_REF_TYPE:-}" = tag ]; then
    printf '%s\n' "${GITHUB_REF_NAME#v}"
else
    cargo=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
    printf '%s-dev.%.8s\n' "$cargo" "${GITHUB_SHA:-$(git rev-parse HEAD)}"
fi
