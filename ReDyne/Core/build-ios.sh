#!/bin/bash
# Called by the ReDyne app target for its active SDK and architectures.
set -euo pipefail
export PATH="$PATH:${CARGO_HOME:-$HOME/.cargo}/bin:/opt/homebrew/bin:/usr/local/bin"
if ! command -v cargo >/dev/null; then
    echo "error: Install Rust with rustup to build the ReDyne core." >&2
    exit 1
fi
core_dir="$(cd "$(dirname "$0")" && pwd)"
export CARGO_TARGET_DIR="$TARGET_TEMP_DIR/redyne-cargo"
profile=dev
artifacts=debug
if [[ "$CONFIGURATION" != Debug ]]; then
    profile=release
    artifacts=release
fi

libraries=()
for arch in $ARCHS; do
    case "${EFFECTIVE_PLATFORM_NAME:--${PLATFORM_NAME}}/$arch" in
        -iphoneos/arm64) target=aarch64-apple-ios ;;
        -iphonesimulator/arm64) target=aarch64-apple-ios-sim ;;
        -iphonesimulator/x86_64) target=x86_64-apple-ios ;;
        -maccatalyst/arm64) target=aarch64-apple-ios-macabi ;;
        -maccatalyst/x86_64) target=x86_64-apple-ios-macabi ;;
        *) echo "error: Unsupported ReDyne core target $PLATFORM_NAME/$arch" >&2; exit 1 ;;
    esac
    cargo build --locked --offline --manifest-path "$core_dir/Cargo.toml" --target "$target" --profile "$profile"
    libraries+=("$CARGO_TARGET_DIR/$target/$artifacts/libredyne_core.a")
done
output="$DERIVED_FILE_DIR/libredyne_core.a"
mkdir -p "$DERIVED_FILE_DIR"
if [[ ${#libraries[@]} -eq 1 ]]; then
    cp "${libraries[0]}" "$output.tmp"
else
    xcrun lipo -create "${libraries[@]}" -output "$output.tmp"
fi
if cmp -s "$output.tmp" "$output"; then
    rm "$output.tmp"
else
    mv "$output.tmp" "$output"
fi
