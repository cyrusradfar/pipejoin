#!/bin/sh
# Local file:// fixtures for scripts/fetch-bench-suite-corpora.sh.
# Covers checksum mismatch, missing member, byte mismatch, offline missing/
# valid/corrupt cache, stream-prefix handling, and files-manifest.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

helper=${PJ_SUITE_HELPER:-$root/target/release/examples/bench_suite}
if [ ! -x "$helper" ]; then
  cargo build --release --locked -p pipejoin-cli --example bench_suite >&2
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/pj-fetch-test.XXXXXX")
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT INT TERM

header=$(printf 'id\turl\trevision_or_etag\tarchive_sha256\tarchive_bytes\tpayload\tmember\textract_rule\tsample_bytes\tsample_sha256\tlicense\tattribution\tnotes')
sha_of() { "$helper" hash "$1"; }
size_of() { wc -c < "$1" | tr -d ' '; }

write_manifest() {
  # file rows...
  out=$1
  shift
  printf '%s\n' "$header" > "$out"
  for row in "$@"; do
    printf '%s\n' "$row" >> "$out"
  done
}

fail_test() {
  echo "FAIL: $1" >&2
  if [ -f "$tmp/last.out" ]; then
    cat "$tmp/last.out" >&2
  fi
  exit 1
}

expect_ok() {
  # description command...
  desc=$1
  shift
  if ! "$@" > "$tmp/last.out" 2>&1; then
    fail_test "$desc (unexpected failure)"
  fi
  echo "ok: $desc"
}

expect_fail() {
  # description expected_substring command...
  desc=$1
  expected=$2
  shift 2
  if "$@" > "$tmp/last.out" 2>&1; then
    fail_test "$desc (unexpected success)"
  fi
  if ! grep -q "$expected" "$tmp/last.out"; then
    echo "FAIL: $desc (missing message: $expected)" >&2
    cat "$tmp/last.out" >&2
    exit 1
  fi
  echo "ok: $desc"
}

mkdir -p "$tmp/fix/src"
printf 'alpha line one\nbeta line two\ngamma line three\ndelta line four\n' > "$tmp/fix/src/member.log"
(cd "$tmp/fix/src" && zip -q -r "$tmp/fix/good.zip" member.log)
tar -czf "$tmp/fix/good.tar.gz" -C "$tmp/fix/src" member.log
cp "$tmp/fix/src/member.log" "$tmp/fix/raw.txt"
gzip -c "$tmp/fix/src/member.log" > "$tmp/fix/stream.txt.gz"

zip_sha=$(sha_of "$tmp/fix/good.zip")
zip_bytes=$(size_of "$tmp/fix/good.zip")
tar_sha=$(sha_of "$tmp/fix/good.tar.gz")
tar_bytes=$(size_of "$tmp/fix/good.tar.gz")
raw_sha=$(sha_of "$tmp/fix/raw.txt")
raw_bytes=$(size_of "$tmp/fix/raw.txt")
member_sha=$(sha_of "$tmp/fix/src/member.log")
member_bytes=$(size_of "$tmp/fix/src/member.log")
"$helper" cut-lines "$tmp/fix/src/member.log" "$tmp/fix/stream.sample" 40 >/dev/null
stream_sha=$(sha_of "$tmp/fix/stream.sample")
stream_bytes=$(size_of "$tmp/fix/stream.sample")

mkdir -p "$tmp/fix/hf/a" "$tmp/fix/hf/b"
printf 'trajectory one\n' > "$tmp/fix/hf/a/one.txt"
printf 'trajectory two\n' > "$tmp/fix/hf/b/two.txt"
hf_manifest="$tmp/fix/hf.sample"
{
  printf 'a/one.txt\t%s\t%s\n' "$(sha_of "$tmp/fix/hf/a/one.txt")" "$(size_of "$tmp/fix/hf/a/one.txt")"
  printf 'b/two.txt\t%s\t%s\n' "$(sha_of "$tmp/fix/hf/b/two.txt")" "$(size_of "$tmp/fix/hf/b/two.txt")"
} > "$hf_manifest"
hf_bytes=$(size_of "$hf_manifest")
hf_sha=$(sha_of "$hf_manifest")

zip_row="zip-ok	file://$tmp/fix/good.zip	rev-1	$zip_sha	$zip_bytes	zip fixture	member.log	zip-member:cut=67108864	$member_bytes	$member_sha	test	test	zip member fixture"
tar_row="tar-ok	file://$tmp/fix/good.tar.gz	rev-1	$tar_sha	$tar_bytes	tar fixture	member.log	tar-gz-member:cut=67108864	$member_bytes	$member_sha	test	test	tar member fixture"
stream_row="stream-ok	file://$tmp/fix/stream.txt.gz	rev-1	-	-	gzip stream prefix	-	gzip-stream-prefix:cut=40	$stream_bytes	$stream_sha	test	test	stream prefix fixture"
raw_row="raw-ok	file://$tmp/fix/raw.txt	rev-1	$raw_sha	$raw_bytes	raw fixture	-	raw:full	$raw_bytes	$raw_sha	test	test	raw fixture"
hf_row="hf-ok	file://$tmp/fix/hf	rev-1	-	-	files manifest	a/one.txt;b/two.txt	files-manifest	$hf_bytes	$hf_sha	test	test	multi-file fixture"

write_manifest "$tmp/valid.tsv" "$zip_row" "$tar_row" "$stream_row" "$raw_row" "$hf_row"
expect_ok "valid fixture fetch" ./scripts/fetch-bench-suite-corpora.sh --manifest "$tmp/valid.tsv" --cache-dir "$tmp/cache"
expect_ok "offline valid cache" ./scripts/fetch-bench-suite-corpora.sh --offline --manifest "$tmp/valid.tsv" --cache-dir "$tmp/cache"

if ! cmp -s "$tmp/cache/stream-ok/sample" "$tmp/fix/stream.sample"; then
  fail_test "stream prefix sample does not match line-boundary cut"
fi
echo "ok: stream prefix sample matches expected cut"
if [ ! -f "$tmp/cache/hf-ok/files/b/two.txt" ]; then
  fail_test "files-manifest files missing"
fi
echo "ok: files-manifest files materialized"

# Corrupt cached sample fails closed offline.
cp -R "$tmp/cache" "$tmp/cache-corrupt"
printf 'x' >> "$tmp/cache-corrupt/zip-ok/sample"
expect_fail "offline corrupt cached sample" "cached sample byte mismatch" \
  ./scripts/fetch-bench-suite-corpora.sh --offline --manifest "$tmp/valid.tsv" --cache-dir "$tmp/cache-corrupt"

# Corrupt manifest-listed file fails closed offline.
cp -R "$tmp/cache" "$tmp/cache-corrupt-file"
printf 'tampered\n' >> "$tmp/cache-corrupt-file/hf-ok/files/a/one.txt"
expect_fail "offline corrupt manifest file" "cached file a/one.txt" \
  ./scripts/fetch-bench-suite-corpora.sh --offline --manifest "$tmp/valid.tsv" --cache-dir "$tmp/cache-corrupt-file"

# Offline missing cache fails closed.
expect_fail "offline missing cache" "missing cached sample" \
  ./scripts/fetch-bench-suite-corpora.sh --offline --manifest "$tmp/valid.tsv" --cache-dir "$tmp/cache-empty"

# Archive checksum mismatch.
bad_archive_row="bad-sha	file://$tmp/fix/good.zip	rev-1	0000000000000000000000000000000000000000000000000000000000000000	$zip_bytes	zip fixture	member.log	zip-member:cut=67108864	$member_bytes	$member_sha	test	test	bad archive sha"
write_manifest "$tmp/bad-sha.tsv" "$bad_archive_row"
expect_fail "archive checksum mismatch" "archive checksum mismatch" \
  ./scripts/fetch-bench-suite-corpora.sh --manifest "$tmp/bad-sha.tsv" --cache-dir "$tmp/cache-bad-sha"

# Sample checksum mismatch.
bad_sample_sha_row="bad-sample-sha	file://$tmp/fix/good.zip	rev-1	$zip_sha	$zip_bytes	zip fixture	member.log	zip-member:cut=67108864	$member_bytes	0000000000000000000000000000000000000000000000000000000000000000	test	test	bad sample sha"
write_manifest "$tmp/bad-sample-sha.tsv" "$bad_sample_sha_row"
expect_fail "sample checksum mismatch" "sample checksum mismatch" \
  ./scripts/fetch-bench-suite-corpora.sh --manifest "$tmp/bad-sample-sha.tsv" --cache-dir "$tmp/cache-bad-sample-sha"

# Missing member.
missing_member_row="bad-member	file://$tmp/fix/good.zip	rev-1	$zip_sha	$zip_bytes	zip fixture	absent.log	zip-member:cut=67108864	$member_bytes	$member_sha	test	test	missing member"
write_manifest "$tmp/missing-member.tsv" "$missing_member_row"
expect_fail "missing member" "missing member: absent.log" \
  ./scripts/fetch-bench-suite-corpora.sh --manifest "$tmp/missing-member.tsv" --cache-dir "$tmp/cache-missing-member"

# Sample byte mismatch.
wrong_bytes=$((member_bytes + 1))
bad_bytes_row="bad-bytes	file://$tmp/fix/good.zip	rev-1	$zip_sha	$zip_bytes	zip fixture	member.log	zip-member:cut=67108864	$wrong_bytes	$member_sha	test	test	byte mismatch"
write_manifest "$tmp/bad-bytes.tsv" "$bad_bytes_row"
expect_fail "sample byte mismatch" "sample byte mismatch" \
  ./scripts/fetch-bench-suite-corpora.sh --manifest "$tmp/bad-bytes.tsv" --cache-dir "$tmp/cache-bad-bytes"

echo "fetch tooling tests: all passed"
