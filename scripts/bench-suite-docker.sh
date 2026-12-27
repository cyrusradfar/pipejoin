#!/bin/sh
# Docker lane for the Pipejoin benchmark suite.
# Usage: scripts/bench-suite-docker.sh [--smoke] [--platform linux/arm64|linux/amd64]
#        scripts/bench-suite-docker.sh --print-platform
#        scripts/bench-suite-docker.sh --test-corrupt-sample
#
# The image is built from benchmarks/docker/Dockerfile with pinned base
# digests and pinned Ubuntu snapshot packages. The runtime container uses
# --network none, explicit CPU/memory limits, and container-local copies of
# manifests and corpus samples (no bind mounts for timed input).
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

image=${PJ_SUITE_DOCKER_IMAGE:-pipejoin-bench-suite:local}
smoke=0
print_platform=0
corrupt_test=0
platform_override=""
while [ $# -gt 0 ]; do
  case "$1" in
    --smoke) smoke=1 ;;
    --print-platform) print_platform=1 ;;
    --test-corrupt-sample) corrupt_test=1 ;;
    --platform)
      shift
      [ $# -gt 0 ] || { echo "bench-suite-docker: --platform needs a value" >&2; exit 2; }
      platform_override=$1
      ;;
    -h|--help)
      echo "usage: scripts/bench-suite-docker.sh [--smoke] [--platform PLATFORM]"
      echo "       scripts/bench-suite-docker.sh --print-platform"
      echo "       scripts/bench-suite-docker.sh --test-corrupt-sample"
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
platform=${platform_override:-${PJ_SUITE_PLATFORM:-linux/$host_platform}}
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

cpus=${PJ_SUITE_DOCKER_CPUS:-4}
memory=${PJ_SUITE_DOCKER_MEMORY:-4g}
dockerfile=benchmarks/docker/Dockerfile
packages_lock=benchmarks/docker/packages.lock
helper=target/release/examples/bench_suite

die() {
  echo "bench-suite-docker: $*" >&2
  exit 1
}

if [ ! -x "$helper" ]; then
  cargo build --release --locked -p pipejoin-cli --example bench_suite >&2
fi

snapshot_url=$(sed -n 's/^SNAPSHOT_URL=//p' "$packages_lock")
snapshot_date=$(sed -n 's/^SNAPSHOT_DATE=//p' "$packages_lock")
[ -n "$snapshot_url" ] || die "missing SNAPSHOT_URL in $packages_lock"
[ -n "$snapshot_date" ] || die "missing SNAPSHOT_DATE in $packages_lock"
grep -q '@sha256:' "$dockerfile" || die "base image digest missing in $dockerfile"
grep -qE '^[a-z0-9.+-]+=[^ ]+$' "$packages_lock" || die "no pinned package versions in $packages_lock"
base_digest=$(sed -n 's/^FROM ubuntu:24.04@\(sha256:[0-9a-f]*\).*/\1/p' "$dockerfile")
[ -n "$base_digest" ] || die "runtime base digest missing in $dockerfile"
lock_sha=$("./$helper" hash "$packages_lock")
apt_packages=$(sed -n 's/^\([a-z0-9][a-z0-9.+-]*=[^ ]*\)$/\1/p' "$packages_lock" | tr '\n' ';' | sed 's/;$//')
apt_snapshot="$snapshot_url date=$snapshot_date"

docker build --platform "$platform" -f "$dockerfile" -t "$image" "$root"
image_digest=$(docker image inspect --format '{{.Id}}' "$image")
echo "bench-suite-docker: platform=$platform host=$host_platform emulated=$emulated cpus=$cpus memory=$memory"
echo "bench-suite-docker: image=$image_digest base=$base_digest snapshot=$snapshot_url date=$snapshot_date"
echo "bench-suite-docker: packages_lock_sha256=$lock_sha"

if [ "$smoke" = "1" ] && [ "$corrupt_test" = "0" ]; then
  docker run --rm --platform "$platform" --network none \
    --cpus "$cpus" --memory "$memory" \
    -e "PJ_SUITE_EMULATED=$emulated" \
    -e "PJ_SUITE_PLATFORM=$platform" \
    -e "PJ_SUITE_IMAGE_DIGEST=$image_digest" \
    -e "PJ_SUITE_BASE_IMAGE_DIGEST=$base_digest" \
    -e "PJ_SUITE_APT_SNAPSHOT=$apt_snapshot" \
    -e "PJ_SUITE_APT_PACKAGES=$apt_packages" \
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
  exit 0
fi

if [ "$corrupt_test" = "0" ]; then
  "$root/scripts/fetch-bench-suite-corpora.sh" --offline >/dev/null
fi

if git_commit=$(git rev-parse HEAD 2>/dev/null); then
  if [ -n "$(git status --porcelain 2>/dev/null)" ]; then
    git_dirty=1
  else
    git_dirty=0
  fi
else
  git_commit=unknown
  git_dirty=1
fi
if [ "$corrupt_test" = "1" ]; then
  run_id=${PJ_SUITE_RUN_ID:-docker-corrupt-test-$$}
else
  run_id=${PJ_SUITE_RUN_ID:-docker-$(date -u +%Y%m%dT%H%M%SZ)}
fi

container="pj-suite-$$"
cleanup_container() {
  if docker container inspect "$container" >/dev/null 2>&1; then
    docker rm -f "$container" >/dev/null 2>&1 || true
  fi
}
trap cleanup_container EXIT INT TERM

if [ "$corrupt_test" = "1" ]; then
  set -- /opt/bench/bench_suite run --root /opt/bench --pj /opt/bench/pj --out /work/out \
    --case search-log-count --runs 1 --warmup 0
else
  set -- /opt/bench/bench_suite run --root /opt/bench --pj /opt/bench/pj --out /work/out
fi

docker create --name "$container" \
  --platform "$platform" --network none \
  --cpus "$cpus" --memory "$memory" \
  -e "PJ_SUITE_EMULATED=$emulated" \
  -e "PJ_SUITE_PLATFORM=$platform" \
  -e "PJ_SUITE_IMAGE_DIGEST=$image_digest" \
  -e "PJ_SUITE_BASE_IMAGE_DIGEST=$base_digest" \
  -e "PJ_SUITE_APT_SNAPSHOT=$apt_snapshot" \
  -e "PJ_SUITE_APT_PACKAGES=$apt_packages" \
  -e "PJ_SUITE_PACKAGES_LOCK_SHA256=$lock_sha" \
  -e "PJ_SUITE_RUN_KIND=docker" \
  -e "PJ_SUITE_RUN_ID=$run_id" \
  -e "PJ_SUITE_CORPORA_DIR=/work/corpora" \
  -e "PJ_SUITE_GIT_COMMIT=$git_commit" \
  -e "PJ_SUITE_GIT_DIRTY=$git_dirty" \
  "$image" "$@" >/dev/null

for manifest in cases.tsv plans.tsv corpora.tsv; do
  docker cp "$root/benchmarks/$manifest" "$container:/opt/bench/benchmarks/$manifest" >/dev/null
done
if [ -d "$root/target/bench-suite/corpora" ]; then
  docker cp "$root/target/bench-suite/corpora" "$container:/work/" >/dev/null
elif [ "$corrupt_test" = "0" ]; then
  die "corpus cache missing: target/bench-suite/corpora (run just bench-suite-fetch)"
fi

if [ "$corrupt_test" = "1" ]; then
  corrupt_tmp=$(mktemp -d "${TMPDIR:-/tmp}/pj-corrupt.XXXXXX")
  printf 'corrupted sample for fail-closed test\n' > "$corrupt_tmp/sample"
  docker cp "$corrupt_tmp/sample" "$container:/work/corpora/loghub-hadoop/sample" >/dev/null
  rm -rf "$corrupt_tmp"
fi

mounts=$(docker inspect --format '{{json .Mounts}}' "$container")
case "$mounts" in
  "[]"|"null"|"") ;;
  *) die "container must not use bind mounts for timed input: $mounts" ;;
esac
echo "bench-suite-docker: container=$container no bind mounts"

if [ "$corrupt_test" = "1" ]; then
  set +e
  output=$(docker start -a "$container" 2>&1)
  status=$?
  set -e
  printf '%s\n' "$output"
  [ "$status" != "0" ] || die "corrupt sample test unexpectedly succeeded"
  printf '%s\n' "$output" | grep -qE "sample (byte|checksum) mismatch" || \
    die "corrupt sample did not fail closed with byte/checksum mismatch"
  echo "bench-suite-docker: corrupt sample failed closed before timing"
  exit 0
fi

if ! docker start -a "$container"; then
  die "full Docker run failed"
fi

results_dir="$root/target/bench-suite/results/$run_id"
rm -rf "$results_dir"
mkdir -p "$results_dir"
docker cp "$container:/work/out/." "$results_dir/" >/dev/null

meta="$results_dir/meta.tsv"
for key in image_digest base_image_digest apt_snapshot apt_packages packages_lock_sha256 \
  cgroup_cpu_max cgroup_cpuset cgroup_memory_max logical_cpus tool_paths tool_versions \
  path_env pj_version pj_sha256 bench_suite_sha256 git_commit manifest_sha256 \
  started_utc finished_utc; do
  value=$(awk -F '\t' -v k="$key" '$1 == k { print $2 }' "$meta")
  [ -n "$value" ] || die "meta field missing or empty: $key"
done
read_meta() {
  awk -F '\t' -v k="$1" '$1 == k { print $2 }' "$meta"
}
emulated_meta=$(read_meta emulated)
dirty_meta=$(read_meta git_dirty)
eligible_meta=$(read_meta host_headline_eligible)
if [ "$emulated_meta" = "1" ] || [ "$dirty_meta" = "1" ]; then
  [ "$eligible_meta" = "0" ] || die "host_headline_eligible must be 0 when emulated or dirty"
fi
if [ "$emulated_meta" = "1" ]; then
  primary_meta=$(read_meta is_primary_host)
  [ "$primary_meta" = "0" ] || die "emulated host must not be primary"
fi
rows=$(($(wc -l < "$results_dir/results.tsv") - 1))
samples=$(($(wc -l < "$results_dir/samples.tsv") - 1))
echo "bench-suite-docker: results=$results_dir rows=$rows samples=$samples host_headline_eligible=$eligible_meta"
