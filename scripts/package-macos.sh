#!/usr/bin/env bash
# Build a self-contained macOS application bundle for Intel or Apple Silicon.
#
# Usage: package-macos.sh TARGET VERSION OUTPUT_DIR [SIGNING_IDENTITY]
# Signing is opt-in. The identity is read as an argument or from
# MACOS_SIGNING_IDENTITY and is never printed by this script.
set -Eeuo pipefail
umask 022

if [[ $# -lt 3 || $# -gt 4 ]]; then
  printf 'usage: %s TARGET VERSION OUTPUT_DIR [SIGNING_IDENTITY]\n' "$0" >&2
  exit 64
fi

target=$1
version=$2
output_dir=$3
signing_identity=${4:-${MACOS_SIGNING_IDENTITY:-}}
case "$target" in
  x86_64-apple-darwin) arch=x86_64 ;;
  aarch64-apple-darwin) arch=arm64 ;;
  *) printf 'unsupported macOS target: %s\n' "$target" >&2; exit 64 ;;
esac
if [[ ! "$version" =~ ^[0-9]+[.][0-9]+[.][0-9]+$ || -z "$output_dir" ]]; then
  echo 'expected a major.minor.patch version and a nonempty output directory' >&2
  exit 64
fi
repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
if [[ "$output_dir" != /* ]]; then output_dir="$repo_root/$output_dir"; fi
cd "$repo_root"
binary="${CARGO_TARGET_DIR:-target}/$target/release/windterm"
app_name=WindTermRust.app
app_dir="$output_dir/$app_name"
mkdir -p "$output_dir"

cargo build --locked --release --package windterm --target "$target" --features native
[[ -f "$binary" ]] || { printf 'missing build output: %s\n' "$binary" >&2; exit 1; }

lipo "$binary" -verify_arch "$arch"
rm -rf "$app_dir"
mkdir -p "$app_dir/Contents/MacOS" "$app_dir/Contents/Resources"
install -m 0755 "$binary" "$app_dir/Contents/MacOS/windterm"
# Finder supplies no CLI arguments. Keep the CLI executable usable on its own.
cat > "$app_dir/Contents/MacOS/launch" <<'LAUNCHER'
#!/bin/sh
exec "$(dirname "$0")/windterm" --window "$@"
LAUNCHER
chmod 0755 "$app_dir/Contents/MacOS/launch"
install -m 0644 "$repo_root/README.md" "$app_dir/Contents/Resources/README.md"
cat > "$app_dir/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>WindTermRust</string>
  <key>CFBundleExecutable</key><string>launch</string>
  <key>CFBundleIdentifier</key><string>io.github.windterm.WindTermRust</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>WindTermRust</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSMultipleInstancesProhibited</key><false/>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app_dir/Contents/Info.plist"
printf 'APPL????' > "$app_dir/Contents/PkgInfo"

if [[ -n "$signing_identity" ]]; then
  codesign --force --deep --options runtime --timestamp \
    --sign "$signing_identity" "$app_dir"
  codesign --verify --deep --strict "$app_dir"
fi

archive="$output_dir/WindTermRust-$version-$arch-macos.zip"
ditto -c -k --sequesterRsrc --keepParent "$app_dir" "$archive"
unzip -tq "$archive"
printf 'Created %s\n' "$archive"
