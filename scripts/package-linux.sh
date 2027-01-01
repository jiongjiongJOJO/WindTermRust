#!/usr/bin/env bash
# Build the Linux binary and assemble the native distribution formats.
#
# Usage: package-linux.sh TARGET VERSION OUTPUT_DIR
# CARGO_CMD can be set to `cross` for a cross build. Set BUILD_FLATPAK=0 to
# skip Flatpak when flatpak-builder and its runtime are not installed locally.
set -Eeuo pipefail

if [[ $# -lt 3 || $# -gt 4 ]]; then
  printf 'usage: %s TARGET VERSION OUTPUT_DIR [FEATURES]\n' "$0" >&2
  exit 64
fi

target=$1
version=$2
output_dir=$3
features=${4:-${CARGO_FEATURES:-native}}
cargo_cmd=${CARGO_CMD:-cargo}
repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
if [[ "$output_dir" != /* ]]; then output_dir="$repo_root/$output_dir"; fi
cd "$repo_root"
build_dir="$repo_root/target/$target/release"
stage=$(mktemp -d "${TMPDIR:-/tmp}/windterm-linux.XXXXXX")
rpm_top=$(mktemp -d "${TMPDIR:-/tmp}/windterm-rpm.XXXXXX")
flatpak_build="$repo_root/packaging/flatpak/build"
cleanup() {
  rm -rf "$stage" "$rpm_top" "$flatpak_build"
}
trap cleanup EXIT

mkdir -p "$output_dir"
if [[ -n "$features" ]]; then
  "$cargo_cmd" build --locked --release --package windterm --target "$target" --features "$features"
else
  "$cargo_cmd" build --locked --release --package windterm --target "$target"
fi

binary="$build_dir/windterm"
[[ -f "$binary" ]] || { printf 'missing build output: %s\n' "$binary" >&2; exit 1; }

deb_arch=amd64
rpm_arch=x86_64
flatpak_arch=x86_64
case "$target" in
  aarch64-*) deb_arch=arm64; rpm_arch=aarch64; flatpak_arch=aarch64 ;;
  x86_64-*) : ;;
  *) printf 'unsupported Linux target: %s\n' "$target" >&2; exit 64 ;;
esac

install -Dm755 "$binary" "$stage/usr/bin/windterm"
install -Dm644 "$repo_root/packaging/deb/windterm.desktop" \
  "$stage/usr/share/applications/io.github.windterm.WindTermRust.desktop"
install -Dm644 "$repo_root/packaging/flatpak/icons/hicolor/scalable/apps/io.github.windterm.WindTermRust.svg" \
  "$stage/usr/share/icons/hicolor/scalable/apps/io.github.windterm.WindTermRust.svg"
install -Dm644 "$repo_root/README.md" "$stage/usr/share/doc/windterm/README.md"

if command -v dpkg-deb >/dev/null 2>&1; then
  install -Dm644 "$repo_root/packaging/deb/control" "$stage/DEBIAN/control"
  sed -i "s/@VERSION@/$version/g; s/@ARCH@/$deb_arch/g" "$stage/DEBIAN/control"
  dpkg-deb --build --root-owner-group "$stage" "$output_dir/windterm_${version}_${deb_arch}.deb" >/dev/null
fi

if command -v rpmbuild >/dev/null 2>&1; then
  mkdir -p "$rpm_top"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
  install -Dm755 "$binary" "$rpm_top/SOURCES/windterm"
  install -Dm644 "$repo_root/packaging/deb/windterm.desktop" "$rpm_top/SOURCES/windterm.desktop"
  install -Dm644 "$repo_root/packaging/flatpak/icons/hicolor/scalable/apps/io.github.windterm.WindTermRust.svg" \
    "$rpm_top/SOURCES/windterm.svg"
  install -Dm644 "$repo_root/packaging/rpm/windterm.spec" "$rpm_top/SPECS/windterm.spec"
  rpmbuild -bb "$rpm_top/SPECS/windterm.spec" --target "$rpm_arch" \
    --define "_topdir $rpm_top" --define "windterm_version $version" >/dev/null
  rpm_file=$(find "$rpm_top/RPMS" -type f -name '*.rpm' -print -quit)
  [[ -n "$rpm_file" ]] && cp "$rpm_file" "$output_dir/windterm-${version}-${rpm_arch}.rpm"
fi

tar -C "$stage" -czf "$output_dir/WindTermRust-${version}-${deb_arch}-linux.tar.gz" usr

if [[ ${BUILD_FLATPAK:-1} != 0 ]] && command -v flatpak-builder >/dev/null 2>&1; then
  mkdir -p "$flatpak_build"
  install -Dm755 "$binary" "$flatpak_build/windterm"
  flatpak_builder_args=(--force-clean --arch "$flatpak_arch")
  flatpak_builder_args+=("$repo_root/packaging/flatpak-build" \
    "$repo_root/packaging/flatpak/io.github.windterm.WindTermRust.yml")
  flatpak-builder "${flatpak_builder_args[@]}" >/dev/null
  if command -v flatpak >/dev/null 2>&1; then
    flatpak_repo=$(mktemp -d "${TMPDIR:-/tmp}/windterm-flatpak-repo.XXXXXX")
    trap 'rm -rf "$stage" "$rpm_top" "$flatpak_build" "$flatpak_repo"' EXIT
    flatpak build-export "$flatpak_repo" "$repo_root/packaging/flatpak-build"
    flatpak build-bundle "$flatpak_repo" \
      "$output_dir/WindTermRust-${version}-${deb_arch}.flatpak" \
      io.github.windterm.WindTermRust
  fi
fi

