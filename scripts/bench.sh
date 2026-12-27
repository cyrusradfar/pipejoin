#!/bin/sh
# Deterministic benchmark and smoke parity runner for Pipejoin.
# Usage: scripts/bench.sh [--smoke] [--fixtures-only]
# Requires Rust (rustc) and standard shell tools; builds target/release/pj separately (just bench).
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

mode=bench
for arg in "$@"; do
  case "$arg" in
    --smoke) mode=smoke ;;
    --fixtures-only) mode=fixtures ;;
    *)
      echo "usage: scripts/bench.sh [--smoke] [--fixtures-only]" >&2
      exit 2
      ;;
  esac
done

pj=${PJ_BENCH_PJ:-$root/target/release/pj}
if [ ! -x "$pj" ]; then
  echo "bench: release binary missing: $pj (run 'just bench' or 'cargo build --release --locked')" >&2
  exit 1
fi

helper="$root/target/bench-helper"
rustc --edition=2024 -O "$root/scripts/bench.rs" -o "$helper"
LC_ALL=C exec "$helper" --mode "$mode" --pj "$pj" --root "$root"
