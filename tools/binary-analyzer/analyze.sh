#!/usr/bin/env bash
set -euo pipefail

# Builds the test binary for each target, and fails if it links a symbol that the library must never need.

cd "$(dirname "$0")/test-binary"

# Panics, `memmove()`, 64-bit division and soft-float routines
FORBIDDEN='core::panicking|memmove|__aeabi_u?ldivmod|__u?divmoddi4|__u?divdi3|__u?moddi3|[ui]64_div_rem|__aeabi_[fd]|__aeabi_u?[il]2[fd]|__(add|sub|mul|div|neg|pow[a-z]*|cmp|eq|ne|lt|le|gt|ge|unord)[sd]f[0-9]|__(float|fix|extend|trunc)[a-z]*[sd]f'

rustup component add llvm-tools
NM="$(rustc --print sysroot)/lib/rustlib/$(rustc --print host-tuple)/bin/llvm-nm"

status=0
for target in thumbv6m-none-eabi thumbv7em-none-eabihf; do
    rustup target add "$target"
    cargo build --release --target "$target"

    symbols=$("$NM" --defined-only --demangle "target/$target/release/strip-sequencer-binary-test")
    if forbidden=$(grep -E "$FORBIDDEN" <<< "$symbols"); then
        echo "$target links what the library must never need:" >&2
        echo "$forbidden" >&2
        status=1
    fi
done
exit $status
