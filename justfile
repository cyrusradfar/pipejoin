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
    cargo test --workspace

test-one pattern:
    cargo test --workspace "{{pattern}}"

build:
    cargo build --workspace

check: fmt-check clippy test

complexity-gate:
    ./scripts/verify-complexity-gate.sh
