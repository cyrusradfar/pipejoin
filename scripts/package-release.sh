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
cp README.md LICENSE-MITNC LICENSE-APACHE "$stage/$name/"
tar -C "$stage" -czf "$out/$name.tar.gz" "$name"
(cd "$out" && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256" 2>/dev/null || sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
