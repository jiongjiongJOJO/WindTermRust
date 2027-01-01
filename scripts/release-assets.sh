#!/usr/bin/env bash
# Print only the files to upload. Without a target, check the merged release.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 VERSION [TARGET]" >&2
  exit 64
fi
version=$1
matched=false
asset() {
  matched=true
  local file="dist/$1"
  if [[ ! -f "$file" || ! -s "$file" ]]; then
    printf 'Missing or empty release file: %s\n' "$file" >&2
    exit 1
  fi
  printf '%s\n' "$file"
}

for arch in x86_64 aarch64; do
  if [[ "$arch" == x86_64 ]]; then
    deb=amd64
    mac=x86_64
    win=x64
  else
    deb=arm64
    mac=arm64
    win=arm64
  fi
  if [[ $# == 1 || $2 == "$arch-unknown-linux-gnu" ]]; then
    asset "windterm_${version}_${deb}.deb"
    asset "windterm-$version-$arch.rpm"
    asset "WindTermRust-$version-$deb-linux.tar.gz"
    asset "WindTermRust-$version-$deb.flatpak"
  fi
  if [[ $# == 1 || $2 == "$arch-apple-darwin" ]]; then
    asset "WindTermRust-$version-$mac-macos.zip"
  fi
  if [[ $# == 1 || $2 == "$arch-pc-windows-msvc" ]]; then
    asset "WindTermRust-$version-$win-windows.zip"
    asset "WindTermRust-$version-$win-setup.exe"
  fi
done
if [[ $matched != true ]]; then
  echo "unsupported release target: $2" >&2
  exit 64
fi
