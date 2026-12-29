#!/bin/sh
# Full parity lane: host versions, larger seeded differential run, pinned corpus fetch,
# and adapted upstream corpus cases. Network is used only to fetch target/corpus/.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

echo "== parity-full host tool versions =="
uname -a
for tool in jq awk grep sed sort tr cut wc uniq head tail cat; do
  path=$(command -v "$tool" 2>/dev/null || true)
  version=$(LC_ALL=C "$tool" --version 2>&1 | head -1 || true)
  echo "  $tool: ${path:-missing}${version:+ ($version)}"
done
for shell_tool in /bin/sh zsh bash fish; do
  if command -v "$shell_tool" >/dev/null 2>&1; then
    version=$("$shell_tool" --version 2>&1 | head -1 || true)
    echo "  $shell_tool: $(command -v "$shell_tool")${version:+ ($version)}"
  fi
done
jq_version=$(LC_ALL=C jq --version 2>&1 || true)
case "$jq_version" in
  jq-1.7.1*) ;;
  *)
    echo "parity-full requires host jq 1.7.1 (found: ${jq_version:-missing})" >&2
    exit 1
    ;;
esac

cases=${PJ_PARITY_CASES:-256}
echo "== differential parity (seeded, cases=$cases) =="
PJ_PARITY_CASES=$cases PJ_PARITY_SEED=${PJ_PARITY_SEED:-0x504A504152495459} \
  cargo test -p pipejoin-cli --test parity differential_parity_seeded_suite -- --nocapture

echo "== pinned corpus fetch and checksum verification =="
./scripts/fetch-parity-corpus.sh scripts/parity-corpus.manifest target/corpus

echo "== adapted upstream corpus =="
PJ_PARITY_CORPUS_DIR="$root/target/corpus" \
  cargo test -p pipejoin-cli --features parity-corpus --test parity upstream_corpus_adaptation -- --nocapture
