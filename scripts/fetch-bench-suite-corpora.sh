#!/bin/sh
# Fetch and verify pinned benchmark-suite corpora samples.
# Usage: scripts/fetch-bench-suite-corpora.sh [--offline] [--manifest PATH] [--cache-dir DIR]
#
# All hashing and line-boundary cutting use the bench_suite helper's pure-std
# SHA-256 (no shasum/sha256sum dependency). Raw corpora stay under target/.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
manifest="$root/benchmarks/corpora.tsv"
cache_dir="$root/target/bench-suite/corpora"
offline=0

while [ $# -gt 0 ]; do
  case "$1" in
    --offline) offline=1 ;;
    --manifest)
      shift
      [ $# -gt 0 ] || { echo "fetch: --manifest needs a value" >&2; exit 2; }
      manifest=$1
      ;;
    --cache-dir)
      shift
      [ $# -gt 0 ] || { echo "fetch: --cache-dir needs a value" >&2; exit 2; }
      cache_dir=$1
      ;;
    -h|--help)
      echo "usage: scripts/fetch-bench-suite-corpora.sh [--offline] [--manifest PATH] [--cache-dir DIR]"
      exit 0
      ;;
    *)
      echo "fetch: unknown argument: $1" >&2
      exit 2
      ;;
  esac
  shift
done

helper=${PJ_SUITE_HELPER:-$root/target/release/examples/bench_suite}
if [ ! -x "$helper" ]; then
  (cd "$root" && cargo build --release --locked -p pipejoin-cli --example bench_suite >&2)
fi
[ -f "$manifest" ] || { echo "fetch: manifest missing: $manifest" >&2; exit 1; }

tmp_root=""
cleanup() {
  if [ -n "$tmp_root" ] && [ -d "$tmp_root" ]; then
    rm -rf "$tmp_root"
  fi
}
trap cleanup EXIT INT TERM

die() {
  echo "fetch: $*" >&2
  exit 1
}

sha_of() {
  "$helper" hash "$1"
}

size_of() {
  wc -c < "$1" | tr -d ' '
}

verify_file() {
  # file expected_bytes expected_sha id label
  file=$1
  expected_bytes=$2
  expected_sha=$3
  id=$4
  label=$5
  [ -f "$file" ] || die "$id: missing $label: $file"
  actual_bytes=$(size_of "$file")
  [ "$actual_bytes" = "$expected_bytes" ] || \
    die "$id: $label byte mismatch: expected $expected_bytes got $actual_bytes"
  actual_sha=$(sha_of "$file")
  [ "$actual_sha" = "$expected_sha" ] || \
    die "$id: $label checksum mismatch: expected $expected_sha got $actual_sha"
}

parse_rule() {
  rule=${1%%:*}
  cap=""
  case "$1" in
    *:full) cap="" ;;
    *:cut=*) cap=${1#*:cut=} ;;
    *:*) die "unknown extract rule suffix: $1" ;;
  esac
}

verify_cached_files() {
  # id manifest_file
  id=$1
  manifest_file=$2
  files_dir="$cache_dir/$id/files"
  while IFS="$(printf '\t')" read -r rel sha bytes; do
    [ -n "$rel" ] || continue
    verify_file "$files_dir/$rel" "$bytes" "$sha" "$id" "cached file $rel"
  done < "$manifest_file"
}

verify_cached() {
  # id rule sample_bytes sample_sha
  id=$1
  rule=$2
  expected_bytes=$3
  expected_sha=$4
  dest="$cache_dir/$id/sample"
  [ -f "$dest" ] || die "$id: missing cached sample: $dest"
  verify_file "$dest" "$expected_bytes" "$expected_sha" "$id" "cached sample"
  if [ "$rule" = "files-manifest" ]; then
    verify_cached_files "$id" "$dest"
  fi
  echo "ok: $id (cached)"
}

fetch_archive() {
  # id url archive_sha archive_bytes dest
  id=$1
  url=$2
  archive_sha=$3
  archive_bytes=$4
  dest=$5
  curl -fsSL "$url" -o "$dest" </dev/null || die "$id: archive download failed: $url"
  if [ "$archive_bytes" != "-" ]; then
    actual_bytes=$(size_of "$dest")
    [ "$actual_bytes" = "$archive_bytes" ] || \
      die "$id: archive byte mismatch: expected $archive_bytes got $actual_bytes"
  fi
  if [ "$archive_sha" != "-" ]; then
    actual_sha=$(sha_of "$dest")
    [ "$actual_sha" = "$archive_sha" ] || \
      die "$id: archive checksum mismatch: expected $archive_sha got $actual_sha"
  fi
}

extract_member_sample() {
  # id rule archive member cap tmp_root
  id=$1
  rule=$2
  archive=$3
  member=$4
  cap=$5
  work=$6
  [ "$member" != "-" ] || die "$id: manifest missing member"
  case "$rule" in
    zip-member)
      listed=$(unzip -Z1 "$archive" "$member" 2>/dev/null || true)
      printf '%s\n' "$listed" | grep -Fx "$member" >/dev/null 2>&1 || \
        die "$id: missing member: $member"
      (unzip -p "$archive" "$member" 2>/dev/null | head -c "$cap") > "$work/raw"
      ;;
    zip-glob)
      listed=$(unzip -Z1 "$archive" "$member" 2>/dev/null || true)
      [ -n "$listed" ] || die "$id: missing member: $member"
      (unzip -p "$archive" "$member" 2>/dev/null | head -c "$cap") > "$work/raw"
      ;;
    tar-gz-member)
      tar -tzf "$archive" "$member" >/dev/null 2>&1 || \
        die "$id: missing member: $member"
      (tar -xzf "$archive" -O "$member" 2>/dev/null | head -c "$cap") > "$work/raw"
      ;;
    *)
      die "$id: unsupported member rule: $rule"
      ;;
  esac
  [ -s "$work/raw" ] || die "$id: extracted member is empty: $member"
  "$helper" cut-lines "$work/raw" "$work/sample" "$cap" >/dev/null
}

fetch_stream_prefix() {
  # id url cap work
  id=$1
  url=$2
  cap=$3
  work=$4
  (curl -fsSL "$url" </dev/null 2>/dev/null | gzip -dc 2>/dev/null | head -c "$cap") > "$work/raw"
  [ -s "$work/raw" ] || die "$id: stream download/decode failed: $url"
  "$helper" cut-lines "$work/raw" "$work/sample" "$cap" >/dev/null
}

fetch_files_manifest() {
  # id url member work
  id=$1
  url=$2
  members=$3
  work=$4
  mkdir -p "$work/files"
  : > "$work/sample"
  for rel in $(printf '%s' "$members" | tr ';' ' '); do
    target="$work/files/$rel"
    mkdir -p "$(dirname "$target")"
    curl -fsSL "$url/$rel" -o "$target" </dev/null || \
      die "$id: missing member or download failed: $rel"
    sha=$(sha_of "$target")
    bytes=$(size_of "$target")
    printf '%s\t%s\t%s\n' "$rel" "$sha" "$bytes" >> "$work/sample"
  done
}

fetch_entry() {
  # fields...
  id=$1
  url=$2
  revision=$3
  archive_sha=$4
  archive_bytes=$5
  payload=$6
  member=$7
  extract_rule=$8
  expected_bytes=$9
  shift 9
  expected_sha=$1
  license=$2
  attribution=$3
  notes=$4
  : "$revision" "$payload" "$license" "$attribution" "$notes"

  parse_rule "$extract_rule"
  if [ "$offline" = "1" ]; then
    verify_cached "$id" "$rule" "$expected_bytes" "$expected_sha"
    return 0
  fi
  if [ -f "$cache_dir/$id/sample" ]; then
    verify_cached "$id" "$rule" "$expected_bytes" "$expected_sha"
    return 0
  fi

  mkdir -p "$cache_dir"
  tmp_root="$cache_dir/.tmp-$id-$$"
  rm -rf "$tmp_root"
  mkdir -p "$tmp_root"

  case "$rule" in
    zip-member|zip-glob|tar-gz-member)
      [ -n "$cap" ] || die "$id: extract rule requires cut=<bytes>: $extract_rule"
      fetch_archive "$id" "$url" "$archive_sha" "$archive_bytes" "$tmp_root/archive"
      extract_member_sample "$id" "$rule" "$tmp_root/archive" "$member" "$cap" "$tmp_root"
      ;;
    gzip-stream-prefix)
      [ -n "$cap" ] || die "$id: extract rule requires cut=<bytes>: $extract_rule"
      fetch_stream_prefix "$id" "$url" "$cap" "$tmp_root"
      ;;
    raw)
      [ "$archive_bytes" != "-" ] || die "$id: raw extract rule requires archive_bytes"
      fetch_archive "$id" "$url" "$archive_sha" "$archive_bytes" "$tmp_root/archive"
      "$helper" cut-lines "$tmp_root/archive" "$tmp_root/sample" "$archive_bytes" >/dev/null
      ;;
    files-manifest)
      [ "$member" != "-" ] || die "$id: files-manifest requires member list"
      fetch_files_manifest "$id" "$url" "$member" "$tmp_root"
      ;;
    *)
      die "$id: unknown extract rule: $extract_rule"
      ;;
  esac

  verify_file "$tmp_root/sample" "$expected_bytes" "$expected_sha" "$id" "sample"
  rm -rf "$cache_dir/$id"
  mkdir -p "$cache_dir/$id"
  mv "$tmp_root/sample" "$cache_dir/$id/sample"
  if [ -d "$tmp_root/files" ]; then
    mv "$tmp_root/files" "$cache_dir/$id/files"
  fi
  rm -rf "$tmp_root"
  tmp_root=""
  echo "fetched: $id (sample $expected_bytes bytes)"
}

header_expected=$(printf 'id\turl\trevision_or_etag\tarchive_sha256\tarchive_bytes\tpayload\tmember\textract_rule\tsample_bytes\tsample_sha256\tlicense\tattribution\tnotes')
exec 3< "$manifest"
IFS= read -r header <&3 || die "manifest is empty: $manifest"
[ "$header" = "$header_expected" ] || die "unexpected manifest header in $manifest"
tab=$(printf '\t')
while IFS="$tab" read -r id url revision archive_sha archive_bytes payload member extract_rule sample_bytes sample_sha license attribution notes <&3; do
  [ -n "$id" ] || continue
  fetch_entry "$id" "$url" "$revision" "$archive_sha" "$archive_bytes" "$payload" "$member" "$extract_rule" "$sample_bytes" "$sample_sha" "$license" "$attribution" "$notes"
done
exec 3<&-
