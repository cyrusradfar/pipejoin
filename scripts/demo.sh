#!/bin/sh
# Pipejoin demo: explain output, activation commands, wrapper example, demo pipeline, speedups.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

pj=${PJ_BENCH_PJ:-$root/target/release/pj}
if [ ! -x "$pj" ]; then
  echo "demo: release binary missing: $pj (run 'just demo' or 'cargo build --release --locked')" >&2
  exit 1
fi

./scripts/bench.sh --fixtures-only >/dev/null

demo_pipeline="cat target/fixtures/access.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 10"

echo "== pj --explain --jobs 4 =="
LC_ALL=C "$pj" --explain --jobs 4 -- "$demo_pipeline"

echo "== activation =="
echo 'eval "$(pj init zsh)"          # zsh 5.x interactive hook'
echo 'eval "$(pj init bash)"         # bash >= 4.0 interactive hook'
echo 'pj init fish | source          # fish interactive hook'
echo '# pj-sh and pj-bash are symlinks to pj for wrapper callers and agents:'
echo "pj-sh -c \"$demo_pipeline\""

echo "== demo pipeline =="
echo "\$ pj --jobs 4 -- \"$demo_pipeline\""
LC_ALL=C "$pj" --jobs 4 -- "$demo_pipeline"

echo "== wrapper smoke (pj-sh symlink) =="
mkdir -p target/demo-bin
ln -sf "$pj" target/demo-bin/pj-sh
wrapper_pipeline="cat target/fixtures/access.log | grep '/api/orders' | wc -l"
echo "\$ target/demo-bin/pj-sh -c \"$wrapper_pipeline\""
LC_ALL=C target/demo-bin/pj-sh -c "$wrapper_pipeline"

echo "== measured speedups =="
./scripts/bench.sh
