#!/bin/bash
set -euo pipefail
if [[ $# != 3 ]]; then
    echo "Usage: $0 MAJOR.MINOR.PATCH BUILD_NUMBER OUTPUT_DIRECTORY" >&2
    exit 2
fi
version=$1
build_number=$2
if ! [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $build_number =~ ^[1-9][0-9]*$ ]]; then
    echo "Invalid version or build number" >&2
    exit 2
fi

mkdir -p "$3"
output=$(cd "$3" && pwd)
project=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
archive="$work/ReDyne.xcarchive"
xcodebuild -project "$project/ReDyne.xcodeproj" -scheme ReDyne -configuration Release \
    -destination 'generic/platform=macOS,variant=Mac Catalyst' -derivedDataPath "$work/DerivedData" \
    -archivePath "$archive" ARCHS='arm64 x86_64' ONLY_ACTIVE_ARCH=NO CODE_SIGNING_ALLOWED=NO \
    MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$build_number" archive

app="$archive/Products/Applications/ReDyne.app"
plist="$app/Contents/Info.plist"
[[ $(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$plist") == "$version" ]]
[[ $(/usr/libexec/PlistBuddy -c 'Print CFBundleVersion' "$plist") == "$build_number" ]]
executable=$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$plist")
architectures=$(xcrun lipo -archs "$app/Contents/MacOS/$executable")
for expected in arm64 x86_64; do
    if [[ " $architectures " != *" $expected "* ]]; then
        echo "Missing $expected in $executable ($architectures)" >&2
        exit 1
    fi
done
codesign --force --sign - --entitlements "$project/Scripts/ReDyne-macOS.entitlements" "$app"

name="ReDyne.v$version.macos-universal.zip"
ditto -c -k --keepParent "$app" "$work/$name"
ditto -x -k "$work/$name" "$work/unpacked"
codesign --verify --deep --strict "$work/unpacked/ReDyne.app"
mv "$work/$name" "$output/$name"
(cd "$output" && shasum -a 256 "$name" > "$name.sha256")
