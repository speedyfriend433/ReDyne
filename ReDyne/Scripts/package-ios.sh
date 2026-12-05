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
    -destination 'generic/platform=iOS' -derivedDataPath "$work/DerivedData" \
    -archivePath "$archive" CODE_SIGNING_ALLOWED=NO \
    MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$build_number" archive

app="$archive/Products/Applications/ReDyne.app"
extension="$app/PlugIns/ReDyn-Share.appex"
for bundle in "$app" "$extension"; do
    plist="$bundle/Info.plist"
    [[ $(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$plist") == "$version" ]]
    [[ $(/usr/libexec/PlistBuddy -c 'Print CFBundleVersion' "$plist") == "$build_number" ]]
    executable=$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$plist")
    xcrun lipo "$bundle/$executable" -verify_arch arm64
done

name="ReDyne.v$version.ipa"
mkdir "$work/Payload"
ditto "$app" "$work/Payload/ReDyne.app"
(cd "$work" && zip -qry "$name" Payload && unzip -tq "$name")
mv "$work/$name" "$output/$name"
(cd "$output" && shasum -a 256 "$name" > "$name.sha256")
