#!/bin/sh
# Docker lane for the Pipejoin benchmark suite.
# Usage: scripts/bench-suite-docker.sh --smoke
# Image is built from benchmarks/docker/Dockerfile with pinned base digests
# and packages; the runtime container uses --network none and no bind mounts.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

image=${PJ_SUITE_DOCKER_IMAGE:-pipejoin-bench-suite:local}
smoke=0
print_platform=0
while [ $# -gt 0 ]; do
  case "$1" in
    --smoke) smoke=1 ;;
    --print-platform) print_platform=1 ;;
    -h|--help)
      echo "usage: scripts/bench-suite-docker.sh [--smoke] [--print-platform]"
      exit 0
      ;;
    *)
      echo "bench-suite-docker: unknown argument: $1" >&2
      exit 2
      ;;
  esac
  shift
done

host_arch=$(uname -m)
case "$host_arch" in
  arm64|aarch64) host_platform=arm64 ;;
  x86_64|amd64) host_platform=amd64 ;;
  *) host_platform=$host_arch ;;
esac
platform=${PJ_SUITE_PLATFORM:-linux/$host_platform}
target_arch=${platform#linux/}
case "$target_arch" in
  arm64|aarch64) target_arch=arm64 ;;
  amd64|x86_64) target_arch=amd64 ;;
esac
if [ "$target_arch" = "$host_platform" ]; then
  emulated=0
else
  emulated=1
fi

if [ "$print_platform" = "1" ]; then
  echo "platform=$platform host=$host_platform emulated=$emulated"
  exit 0
fi
if [ "$smoke" != "1" ]; then
  echo "bench-suite-docker: full Docker lane is not implemented yet (use --smoke)" >&2
  exit 2
fi

cpus=${PJ_SUITE_DOCKER_CPUS:-2}
memory=${PJ_SUITE_DOCKER_MEMORY:-2g}
dockerfile=benchmarks/docker/Dockerfile
packages_lock=benchmarks/docker/packages.lock

snapshot_url=$(sed -n 's/^SNAPSHOT_URL=//p' "$packages_lock")
[ -n "$snapshot_url" ] || { echo "bench-suite-docker: missing SNAPSHOT_URL in $packages_lock" >&2; exit 1; }
if ! grep -q '@sha256:' "$dockerfile"; then
  echo "bench-suite-docker: base image digest missing in $dockerfile" >&2
  exit 1
fi
if ! grep -qE '^[a-z0-9.+-]+=[^ ]+$' "$packages_lock"; then
  echo "bench-suite-docker: no pinned package versions in $packages_lock" >&2
  exit 1
fi
base_digest=$(sed -n 's/^FROM ubuntu:24.04@\(sha256:[0-9a-f]*\).*/\1/p' "$dockerfile")
lock_sha=$("./target/release/examples/bench_suite" hash "$packages_lock" 2>/dev/null || {
  cargo build --release --locked -p pipejoin-cli --example bench_suite >&2
  ./target/release/examples/bench_suite hash "$packages_lock"
})

docker build --platform "$platform" -f "$dockerfile" -t "$image" "$root"
image_digest=$(docker image inspect --format '{{.Id}}' "$image")
echo "bench-suite-docker: platform=$platform host=$host_platform emulated=$emulated"
echo "bench-suite-docker: image=$image_digest base=$base_digest snapshot=$snapshot_url"
echo "bench-suite-docker: packages_lock_sha256=$lock_sha"

docker run --rm --platform "$platform" --network none \
  --cpus "$cpus" --memory "$memory" \
  -e "PJ_SUITE_EMULATED=$emulated" \
  -e "PJ_SUITE_PLATFORM=$platform" \
  -e "PJ_SUITE_IMAGE_DIGEST=$image_digest" \
  -e "PJ_SUITE_BASE_IMAGE_DIGEST=$base_digest" \
  -e "PJ_SUITE_APT_SNAPSHOT=$snapshot_url" \
  -e "PJ_SUITE_PACKAGES_LOCK_SHA256=$lock_sha" \
  "$image" \
  sh -c '
    set -eu
    for tool in gcc clang cc rustc cargo curl wget; do
      if command -v "$tool" >/dev/null 2>&1; then
        echo "unexpected tool in runtime image: $tool" >&2
        exit 1
      fi
    done
    jq --version | grep -q "jq-1.7.1"
    gawk --version | head -1 | grep -q "GNU Awk"
    awk --version | head -1 | grep -q "GNU Awk"
    locale -a | tr "[:upper:]" "[:lower:]" | grep -q "en_us"
    echo "runtime image checks: no compiler or network tools; gawk/awk/locales/jq ok"
    /opt/bench/bench_suite verify-file /opt/bench/packages.lock "$(wc -c < /opt/bench/packages.lock | tr -d " ")" "'"$lock_sha"'"
    /opt/bench/bench_suite smoke --root /opt/bench --pj /opt/bench/pj --out /work/out
  '
