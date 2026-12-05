#!/bin/sh
set -eu
if [ "$#" -ne 1 ]; then echo "Usage: $0 path-to-Mach-O" >&2; exit 2; fi
project=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
bench_dir=$(mktemp -d)
trap 'rm -rf "$bench_dir"' EXIT
export CARGO_TARGET_DIR="$bench_dir/target"
cargo build --manifest-path "$project/Core/Cargo.toml" --release --locked --offline
xcrun swiftc -O -whole-module-optimization -module-cache-path "$bench_dir/modules" \
    -import-objc-header "$project/ReDyne/Models/SymbolTable.h" \
    "$project/Benchmarks/SymbolIndexes.swift" "$CARGO_TARGET_DIR/release/libredyne_core.a" \
    -o "$bench_dir/symbol-indexes"
"$bench_dir/symbol-indexes" "$1"
