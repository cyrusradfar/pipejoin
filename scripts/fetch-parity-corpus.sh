#!/bin/sh
# Fetch, checksum-verify, and extract the pinned parity corpus.
# Fails closed on missing archive/download errors/checksum mismatches.
set -eu

manifest=${1:-scripts/parity-corpus.manifest}
dest_root=${2:-target/corpus}
src_dir="$dest_root/src"
extract_marks="$dest_root/.extracted"

if [ ! -f "$manifest" ]; then
  echo "corpus: manifest not found: $manifest" >&2
  exit 1
fi

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    echo "corpus: no sha256 tool (need sha256sum or shasum)" >&2
    exit 1
  fi
}

fetch_one() {
  url=$1
  target=$2
  expected=$3
  mkdir -p "$(dirname "$target")"
  if [ -f "$target" ]; then
    actual=$(sha256_file "$target")
    if [ "$actual" != "$expected" ]; then
      echo "corpus: checksum mismatch for cached $target" >&2
      echo "  expected=$expected" >&2
      echo "  actual=$actual" >&2
      exit 1
    fi
    return 0
  fi
  part="$target.part.$$"
  if ! curl -fsSL --retry 2 --connect-timeout 20 -o "$part" "$url"; then
    rm -f "$part"
    echo "corpus: download failed: $url" >&2
    exit 1
  fi
  actual=$(sha256_file "$part")
  if [ "$actual" != "$expected" ]; then
    rm -f "$part"
    echo "corpus: checksum mismatch for $target" >&2
    echo "  expected=$expected" >&2
    echo "  actual=$actual" >&2
    exit 1
  fi
  mv "$part" "$target"
}

mkdir -p "$src_dir" "$extract_marks" "$dest_root/raw"
while IFS='|' read -r suite kind reference url expected dest license || [ -n "${suite:-}" ]; do
  case "${suite:-}" in
    ''|'#'*) continue ;;
  esac
  target="$dest_root/$dest"
  fetch_one "$url" "$target" "$expected"
  if [ "$kind" = archive ]; then
    marker="$extract_marks/$(basename "$dest").sha256"
    if [ ! -f "$marker" ] || [ "$(cat "$marker")" != "$expected" ]; then
      tar -xf "$target" -C "$src_dir"
      printf '%s\n' "$expected" > "$marker"
    fi
  fi
  printf 'corpus: %s %s verified (%s)\n' "$suite" "$dest" "$license"
done < "$manifest"
