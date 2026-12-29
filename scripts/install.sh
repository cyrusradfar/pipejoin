#!/bin/sh
# Install Pipejoin from a GitHub Release (or a local fake layout via PJ_RELEASE_BASE_URL).
# Installs pj plus pj-sh/pj-bash symlinks and prints next steps; never edits rc files.
set -eu

version=${PJ_VERSION:-0.1.2}
install_dir=${PJ_INSTALL_DIR:-$HOME/.local/bin}
release_base=${PJ_RELEASE_BASE_URL:-https://github.com/cyrusradfar/pipejoin/releases/download/v${version}}
release_base=${release_base%/}

os=$(uname -s)
arch=$(uname -m)
case "${os}-${arch}" in
  Darwin-arm64)
    target=aarch64-apple-darwin
    ;;
  Darwin-x86_64)
    target=x86_64-apple-darwin
    ;;
  Linux-x86_64|Linux-amd64)
    target=x86_64-unknown-linux-musl
    ;;
  Linux-aarch64|Linux-arm64)
    target=aarch64-unknown-linux-musl
    ;;
  *)
    echo "install: unsupported platform: ${os} ${arch}" >&2
    exit 1
    ;;
esac

asset="pipejoin-${version}-${target}.tar.gz"
checksum_asset="${asset}.sha256"

checksum_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    echo "install: no sha256 tool found (need sha256sum or shasum)" >&2
    exit 1
  fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fetch() {
  url=$1
  dest=$2
  if ! curl -fsSL --retry 2 --connect-timeout 20 -o "$dest" "$url"; then
    echo "install: failed to fetch ${url}" >&2
    exit 1
  fi
}

fetch "${release_base}/${asset}" "$tmp/${asset}"
fetch "${release_base}/${checksum_asset}" "$tmp/${checksum_asset}"

expected=$(awk 'NR == 1 { print $1 }' "$tmp/${checksum_asset}" | tr 'A-F' 'a-f')
actual=$(checksum_file "$tmp/${asset}")
if [ -z "$expected" ] || [ "$actual" != "$expected" ]; then
  echo "install: checksum mismatch for ${asset}" >&2
  echo "  expected: ${expected:-<missing>}" >&2
  echo "  actual:   ${actual}" >&2
  exit 1
fi

tar -xzf "$tmp/${asset}" -C "$tmp"
staged="$tmp/pipejoin-${version}-${target}/pj"
if [ ! -f "$staged" ]; then
  echo "install: release archive missing pj binary: ${staged}" >&2
  exit 1
fi

mkdir -p "$install_dir"
install -m 0755 "$staged" "$install_dir/pj"
ln -sf pj "$install_dir/pj-sh"
ln -sf pj "$install_dir/pj-bash"

installed_version=$("$install_dir/pj" --version)
echo "Installed ${installed_version} to ${install_dir}/pj"
echo "Created wrapper symlinks: ${install_dir}/pj-sh -> pj and ${install_dir}/pj-bash -> pj"

case ":${PATH:-}:" in
  *":${install_dir}:"*) ;;
  *)
    echo
    echo "Add ${install_dir} to PATH:"
    echo "  export PATH=\"${install_dir}:\$PATH\""
    ;;
esac

cat <<EOF

Next steps (this installer did not edit any shell rc files):

  Activate the interactive hook in your shell startup (LC_ALL=C is required for fused routing):
    export LC_ALL=C
    zsh (5.x):        eval "\$(pj init zsh)"
    bash (>= 4.0):    eval "\$(pj init bash)"
    fish:             pj init fish | source

  Or use the wrappers for scripts and agents (LC_ALL=C required for fusion):
    pj-sh -c '<pipeline>'
    pj-bash -c '<pipeline>'

  Check the plan without running:
    LC_ALL=C pj --explain --jobs 4 -- '<pipeline>'

  Disable hook/wrapper routing for one session:
    export PJ_DISABLE=1

  See also: macOS /bin/bash 3.2 has no interactive hook (use a newer bash or wrappers).
EOF
