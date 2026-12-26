#!/usr/bin/env bash
set -euo pipefail
cache="$HOME/.cache/yuos-p0"
if [[ -x "$cache/cargo/bin/rustc" ]]; then
    export CARGO_HOME="$cache/cargo" RUSTUP_HOME="$cache/rustup" PATH="$cache/cargo/bin:$PATH"
fi
out=$(mktemp -d)
trap 'rm -f -- "$out/check" "$out/log"; rmdir "$out"' EXIT
rustc --edition 2024 --test -D warnings products/settings/native/yuos-settings/yuos-settings/tests/installed_visibility.rs -o "$out/check"
"$out/check" --test-threads=1 | tee "$out/log"
grep -q '8 passed; 0 failed; 0 ignored' "$out/log"
