set shell := ["/bin/sh", "-cu"]

default:
    @just --list

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo test --workspace --all-targets

test-one pattern:
    cargo test --workspace --all-targets "{{pattern}}"

build:
    cargo build --workspace

check: fmt-check clippy test

parity:
    PJ_PARITY_CASES=${PJ_PARITY_CASES:-64} cargo test -p pipejoin-cli --test parity -- --nocapture

parity-full:
    ./scripts/parity-full.sh

verify: check
    PJ_PARITY_CASES=${PJ_PARITY_CASES:-16} cargo test -p pipejoin-cli --test parity -- --nocapture
    cargo build --release --locked

bench:
    cargo build --release --locked
    ./scripts/bench.sh

bench-suite-test:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo build --release --locked -p pipejoin-cli --bin pj --example bench_suite
    cargo test -p pipejoin-cli --example bench_suite
    ./scripts/bench-suite.sh selftest
    ./scripts/test-fetch-bench-suite-corpora.sh

bench-suite-smoke:
    cargo build --release --locked -p pipejoin-cli --bin pj --example bench_suite
    ./scripts/bench-suite.sh smoke

bench-suite:
    cargo build --release --locked -p pipejoin-cli --bin pj --example bench_suite
    ./scripts/bench-suite.sh run

bench-suite-fetch:
    cargo build --release --locked -p pipejoin-cli --example bench_suite
    ./scripts/fetch-bench-suite-corpora.sh

bench-suite-docker *args:
    ./scripts/bench-suite-docker.sh {{args}}

bench-suite-report *args:
    cargo build --release --locked -p pipejoin-cli --example bench_suite
    ./scripts/bench-suite.sh report {{args}}

bench-suite-census:
    cargo build --release --locked -p pipejoin-cli --example bench_suite
    ./scripts/bench-suite.sh census

bench-suite-replay:
    cargo build --release --locked -p pipejoin-cli --example bench_suite
    ./scripts/bench-suite.sh replay

bench-suite-calc:
    cargo build --release --locked -p pipejoin-cli --example bench_suite
    ./scripts/bench-suite.sh calc

bench-suite-export *args:
    cargo build --release --locked -p pipejoin-cli --example bench_suite
    ./scripts/bench-suite.sh export {{args}}

demo:
    cargo build --release --locked
    ./scripts/demo.sh

complexity-gate:
    ./scripts/verify-complexity-gate.sh
