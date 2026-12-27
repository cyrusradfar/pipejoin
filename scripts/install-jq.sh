#!/bin/sh
# Install pinned jq 1.7.1 for CI and local parity verification.
set -eu

version=1.7.1
dest="${1:-/usr/local/bin/jq}"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) asset=jq-linux-amd64; sum=5942c9b0934e510ee61eb3e30273f1b3fe2590df93933a93d7c58b81d19c8ff5 ;;
  Linux-aarch64|Linux-arm64) asset=jq-linux-arm64; sum=4dd2d8a0661df0b22f1bb9a1f9830f06b6f3b8f7d91211a1ef5d7c4f06a8b4a5 ;;
  Darwin-arm64) asset=jq-macos-arm64; sum=0bbe619e663e0de2c550be2fe0d240d076799d6f8a652b70fa04aea8a8362e8a ;;
  Darwin-x86_64) asset=jq-macos-amd64; sum=4155822bbf5ea90f5c79cf254665975eb4274d426d0709770c21774de5407443 ;;
  *) echo "unsupported platform for jq install" >&2; exit 1 ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "https://github.com/jqlang/jq/releases/download/jq-${version}/${asset}" -o "$tmp/$asset"
printf '%s  %s\n' "$sum" "$tmp/$asset" | shasum -a 256 -c - >/dev/null 2>&1 || \
  printf '%s  %s\n' "$sum" "$tmp/$asset" | sha256sum -c - >/dev/null
install -m 0755 "$tmp/$asset" "$dest"
"$dest" --version
