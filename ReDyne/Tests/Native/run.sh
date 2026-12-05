#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
analysis_test_dir=$(mktemp -d "${TMPDIR:-/tmp}/redyne-analysis.XXXXXX")
trap 'rm -rf "$analysis_test_dir"' EXIT HUP INT TERM
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$analysis_test_dir/target}"
cargo test --manifest-path Core/Cargo.toml --locked --offline
cargo build --manifest-path Core/Cargo.toml --locked --offline
archive="$CARGO_TARGET_DIR/debug/libredyne_core.a"

clang -std=c11 -g -O1 -fsanitize=address,undefined -fno-omit-frame-pointer \
    -IReDyne/Models Tests/Native/AnalysisEngineTests.c "$archive" -o "$analysis_test_dir/analysis-tests"
"$analysis_test_dir/analysis-tests"

swiftc -module-cache-path "$analysis_test_dir/swift-cache" -IReDyne/Models \
    -import-objc-header Tests/Native/ServiceTestBridge.h \
    Tests/Native/PseudocodeServiceTests.swift ReDyne/Services/PseudocodeService.swift \
    "$archive" -o "$analysis_test_dir/service-tests"
"$analysis_test_dir/service-tests"

sh Tests/Native/run-navigation-history.sh

# In an unsandboxed process Foundation can report a scope for an ordinary file URL.
bundle="$analysis_test_dir/FileAccessTests.app"
binary="$bundle/Contents/MacOS/file-access-tests"
mkdir -p "$bundle/Contents/MacOS"
plist="$bundle/Contents/Info.plist"
plutil -create xml1 "$plist"
plutil -insert CFBundleIdentifier -string com.jian.ReDyne.FileAccessTests "$plist"
plutil -insert CFBundleExecutable -string file-access-tests "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
swiftc -module-cache-path "$analysis_test_dir/swift-cache" \
    ReDyne/Services/BinaryFileAccess.swift Tests/Native/BinaryFileAccessTests.swift -o "$binary"
codesign --force --sign - --entitlements Scripts/ReDyne-macOS.entitlements "$bundle"
"$binary"
