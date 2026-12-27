# syntax=docker/dockerfile:1
# Pinned two-stage image for the Pipejoin benchmark-suite Docker lane.
# Builder: pinned rust:1.93.1 compiles pj + bench_suite and the pinned jq.
# Runtime: pinned ubuntu:24.04 + pinned snapshot packages, no compiler, no
# network tools. Timed inputs are copied into container-local storage; there
# are no bind mounts for measured data.

FROM rust:1.93.1@sha256:ecbe59a8408895edd02d9ef422504b8501dd9fa1526de27a45b73406d734d659 AS builder

WORKDIR /src

# jq 1.7.1 via the existing checksum-pinned installer (builder has curl).
COPY scripts/install-jq.sh /usr/local/bin/install-jq.sh
RUN chmod 0755 /usr/local/bin/install-jq.sh \
    && mkdir -p /opt/bench \
    && /usr/local/bin/install-jq.sh /opt/bench/jq

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
COPY benchmarks/common.rs ./benchmarks/common.rs
RUN cargo build --release --locked -p pipejoin-cli --bin pj --example bench_suite \
    && cp target/release/pj /opt/bench/pj \
    && cp target/release/examples/bench_suite /opt/bench/bench_suite

FROM ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09 AS runtime

# Trust store from the builder so apt can verify the HTTPS snapshot archive.
RUN mkdir -p /etc/ssl/certs
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY benchmarks/docker/packages.lock /opt/bench/packages.lock

# Pin apt to the Ubuntu snapshot date and install exact package versions.
RUN set -eu; \
    snapshot=$(sed -n 's/^SNAPSHOT_URL=//p' /opt/bench/packages.lock); \
    [ -n "$snapshot" ] || { echo "packages.lock missing SNAPSHOT_URL" >&2; exit 1; }; \
    printf '%s\n' \
      'Types: deb' \
      "URIs: $snapshot" \
      'Suites: noble noble-updates noble-backports noble-security' \
      'Components: main restricted universe multiverse' \
      'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg' \
      > /etc/apt/sources.list.d/ubuntu.sources; \
    rm -f /etc/apt/sources.list; \
    packages=$(sed -n 's/^\([a-z0-9][a-z0-9.+-]*=[^ ]*\)$/\1/p' /opt/bench/packages.lock | tr '\n' ' '); \
    [ -n "$packages" ] || { echo "packages.lock has no packages" >&2; exit 1; }; \
    apt-get update; \
    apt-get install -y --no-install-recommends $packages; \
    rm -rf /var/lib/apt/lists/*; \
    locale-gen en_US.UTF-8; \
    ln -sf /usr/bin/gawk /usr/bin/awk

COPY --from=builder /opt/bench/jq /usr/local/bin/jq
COPY --from=builder /opt/bench/pj /opt/bench/pj
COPY --from=builder /opt/bench/bench_suite /opt/bench/bench_suite
COPY benchmarks/cases.tsv benchmarks/plans.tsv benchmarks/corpora.tsv /opt/bench/benchmarks/
RUN chmod 0755 /opt/bench/pj /opt/bench/bench_suite /usr/local/bin/jq

ENV PATH=/usr/local/bin:/usr/bin:/bin \
    LC_ALL=C

WORKDIR /work
