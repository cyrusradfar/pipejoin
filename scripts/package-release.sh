#!/bin/sh
# Package a release binary and checksum. Usage: package-release.sh <target> <binary> <version> <out-dir>
set -eu
target=$1
binary=$2
version=$3
out=$4
name="pipejoin-${version}-${target}"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$name" "$out"
cp "$binary" "$stage/$name/pj"
case "$target" in
  *apple-darwin)
    if ! command -v codesign >/dev/null 2>&1; then
      echo "package-release: codesign is required for ${target}" >&2
      exit 1
    fi
    codesign --force --sign - "$stage/$name/pj"
    codesign --verify --verbose "$stage/$name/pj"
    ;;
esac
cp README.md LICENSE-MITNC "$stage/$name/"
case "$(uname -s)" in
  Darwin)
    COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata -C "$stage" -czf "$out/$name.tar.gz" "$name"
    ;;
  *)
    tar -C "$stage" -czf "$out/$name.tar.gz" "$name"
    ;;
esac
(cd "$out" && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256" 2>/dev/null || sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
