#!/bin/sh
# Entry point for the Pipejoin benchmark suite tooling (bench_suite example).
# Usage: scripts/bench-suite.sh <selftest|hash|verify-sha256|smoke|run> [flags]
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

cmd=${1:-}
if [ $# -gt 0 ]; then
  shift
fi

helper=target/release/examples/bench_suite
case "$cmd" in
  selftest|hash|verify-sha256|verify-file|cut-lines|slice|report|census|replay|calc|export)
    ;;
  smoke|run)
    pj=${PJ_SUITE_PJ:-target/release/pj}
    if [ ! -x "$pj" ]; then
      echo "bench-suite: pj binary missing: $pj (run 'just bench-suite-smoke' or build release)" >&2
      exit 1
    fi
    ;;
  *)
    echo "usage: scripts/bench-suite.sh <selftest|hash|verify-sha256|verify-file|cut-lines|slice|smoke|run|report|census|replay|calc|export> [flags]" >&2
    exit 2
    ;;
esac

if [ ! -x "$helper" ]; then
  cargo build --release --locked -p pipejoin-cli --example bench_suite >&2
fi

case "$cmd" in
  selftest|hash|verify-sha256|verify-file|cut-lines|slice)
    exec "./$helper" "$cmd" "$@"
    ;;
  report)
    exec "./$helper" report --root "$root" "$@"
    ;;
  census)
    exec "./$helper" census --root "$root" "$@"
    ;;
  replay)
    exec "./$helper" replay --root "$root" "$@"
    ;;
  calc)
    exec "./$helper" calc --root "$root" "$@"
    ;;
  export)
    exec "./$helper" export --root "$root" "$@"
    ;;
  smoke|run)
    exec "./$helper" "$cmd" --root "$root" --pj "$pj" "$@"
    ;;
esac
