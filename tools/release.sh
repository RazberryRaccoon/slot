#!/usr/bin/env bash
# Publish a release of this fork that the RG SP installs from Settings > Check for Updates.
#
#   tools/release.sh 1.16.0.1 "What changed, in a line or two"
#
# Versions are the upstream slot version this fork is based on plus a fourth number for our own
# releases (1.16.0.1, 1.16.0.2, ...). After merging a newer upstream, start again from it
# (1.17.0.1). Tags are fork-v<version>: upstream's release workflow only fires on v* tags.
#
# It builds the device tree with the version stamped in, zips its System folder the way slot's
# updater expects (slot-v<version>/System/...), writes versions.json (what the device reads to
# see what's newest), and creates a GitHub release with both files. The device fetches
# releases/latest/download/versions.json, so the newest release is always the one offered.
set -euo pipefail

VER=${1:?usage: tools/release.sh <version> [notes]}
NOTES=${2:-}
REPO=RazberryRaccoon/slot
TAG="fork-v$VER"

[[ $VER =~ ^[0-9]+(\.[0-9]+){3}$ ]] || { echo "version must look like 1.16.0.1" >&2; exit 1; }
cd "$(dirname "$0")/.."

if ! git diff --quiet || ! git diff --cached --quiet; then
  echo "commit your changes first: a release must match a pushed commit" >&2
  exit 1
fi
if gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1; then
  echo "$TAG already exists; pick a higher version" >&2
  exit 1
fi

git push origin HEAD

export SLOT_VERSION=$VER
task dist:device
strings dist-device/System/slot > target/release-strings.txt
grep -qF "$VER" target/release-strings.txt || {
  echo "the built slot doesn't carry version $VER" >&2
  exit 1
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name="slot-v$VER"
zip="$name-h700.zip"
mkdir -p "$work/$name"
cp -R dist-device/System "$work/$name/System"
find "$work" -name '.DS_Store' -delete
(cd "$work" && zip -qry -X "$zip" "$name")

size=$(stat -f %z "$work/$zip")
sha=$(shasum -a 256 "$work/$zip" | cut -d' ' -f1)
entry=$(printf '{ "version": "%s", "tag": "%s", "zip": "%s", "size": %s, "sha256": "%s" }' \
  "$VER" "$TAG" "$zip" "$size" "$sha")
printf '{\n  "stable": %s,\n  "current": %s\n}\n' "$entry" "$entry" > "$work/versions.json"

gh release create "$TAG" "$work/$zip" "$work/versions.json" \
  --repo "$REPO" \
  --target "$(git rev-parse HEAD)" \
  --title "slot fork $VER" \
  --notes "${NOTES:-Fork release $VER.}" \
  --latest

echo "released $TAG ($size bytes, sha256 $sha)"
