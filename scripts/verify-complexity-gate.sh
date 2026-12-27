#!/bin/sh
# Verify that the cognitive complexity ceiling in clippy.toml (threshold 9) is active.
# The fixture lives under target/ only and is never committed or compiled as production code.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
fixture="$root/target/complexity-gate"
rm -rf "$fixture"
mkdir -p "$fixture/src"
cp "$root/clippy.toml" "$fixture/clippy.toml"

cat > "$fixture/Cargo.toml" <<'EOF'
[package]
name = "complexity-fixture"
version = "0.0.0"
edition = "2024"

[workspace]
EOF

cat > "$fixture/src/lib.rs" <<'EOF'
//! Complexity gate fixture.

/// Intentionally exceeds the cognitive complexity ceiling of 9.
pub fn too_complex(x: i32, y: i32) -> i32 {
    let mut total = 0;
    if x > 0 {
        if y > 0 {
            for i in 0..x {
                if i % 2 == 0 {
                    total += i;
                } else if i % 3 == 0 {
                    total -= i;
                } else {
                    total += y;
                }
            }
        } else if y < 0 {
            while total < 10 {
                if x > 2 {
                    total += 2;
                } else {
                    total += 1;
                }
            }
        }
    } else if x < 0 {
        match y {
            0 => total = 1,
            1 => total = 2,
            _ => total = 3,
        }
    }
    total
}
EOF

status=0
output=$(cargo clippy --quiet --manifest-path "$fixture/Cargo.toml" -- -D warnings -W clippy::cognitive_complexity 2>&1) || status=$?
rm -rf "$fixture"
if [ "$status" -eq 0 ]; then
    echo "complexity gate failed: expected clippy to reject the fixture" >&2
    exit 1
fi
if ! printf '%s\n' "$output" | grep -q "cognitive_complexity"; then
    echo "complexity gate failed: clippy did not report cognitive_complexity" >&2
    printf '%s\n' "$output" >&2
    exit 1
fi
echo "complexity gate verified: threshold 9 rejects the fixture"
