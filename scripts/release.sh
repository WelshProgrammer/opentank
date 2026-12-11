#!/bin/sh
# Publishes a tagged release from the release job: writes a SHA256SUMS file for every package
# and installer under dist/, then creates the GitHub release that holds them. A tag with a
# suffix, such as v0.1.0-rc1, is published as a pre-release. Needs gh, with GH_TOKEN set.
set -eu

[ "${GITHUB_REF_TYPE:-}" = tag ] || { echo "run from a tag's workflow run" >&2; exit 1; }
tag=$GITHUB_REF_NAME
version=${tag#v}
cargo_version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
if [ "$(printf '%s' "$version" | sed 's/[-+].*//')" != "$cargo_version" ]; then
    echo "tag $tag is version $version but Cargo.toml says $cargo_version" >&2
    exit 1
fi

cd dist
set -- *.tar.gz *.deb *.zip *.exe
for file; do
    [ -f "$file" ] || { echo "no package matches $file" >&2; exit 1; }
done
sha256sum "$@" > SHA256SUMS

case "$version" in
    *-*) prerelease=--prerelease ;;
    *) prerelease= ;;
esac
gh release create "$tag" "$@" SHA256SUMS --repo "$GITHUB_REPOSITORY" --verify-tag $prerelease \
    --title "opentank $version" \
    --notes "opentank $version. You need your own Tanktics CD: see MANUAL.md in the package."
echo "released $version"
