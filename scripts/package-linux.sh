#!/usr/bin/env bash
# Build the Linux binary and assemble the native distribution formats.
# CARGO_CMD may point to cross. BUILD_FLATPAK accepts auto (default), 0 or 1.
set -Eeuo pipefail
umask 022

if [[ $# -lt 3 || $# -gt 4 ]]; then
  printf 'usage: %s TARGET VERSION OUTPUT_DIR [FEATURES]\n' "$0" >&2
  exit 64
fi

target=$1
version=$2
output_dir=$3
features=${4:-${CARGO_FEATURES:-native}}
case "$target" in
  x86_64-unknown-linux-gnu) deb_arch=amd64; arch=x86_64 ;;
  aarch64-unknown-linux-gnu) deb_arch=arm64; arch=aarch64 ;;
  *) printf 'unsupported Linux target: %s\n' "$target" >&2; exit 64 ;;
esac
if [[ ! "$version" =~ ^[0-9]+[.][0-9]+[.][0-9]+$ || -z "$output_dir" ]]; then
  echo 'expected a major.minor.patch version and a nonempty output directory' >&2
  exit 64
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."
mkdir -p "$output_dir"
output_dir=$(cd "$output_dir" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/windterm-linux.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "$work"' EXIT
stage="$work/debian/windterm"
app_id=io.github.windterm.WindTermRust
icon="icons/hicolor/scalable/apps/$app_id.svg"

"${CARGO_CMD:-cargo}" build --locked --release --package windterm --target "$target" --features "$features"
binary="${CARGO_TARGET_DIR:-target}/$target/release/windterm"
[[ -x "$binary" ]] || { printf 'missing build output: %s\n' "$binary" >&2; exit 1; }

install -Dm755 "$binary" "$stage/usr/bin/windterm"
install -Dm644 packaging/deb/windterm.desktop "$stage/usr/share/applications/$app_id.desktop"
install -Dm644 "packaging/flatpak/$icon" "$stage/usr/share/$icon"
install -Dm644 README.md "$stage/usr/share/doc/windterm/README.md"
# Keep the package installable even under a setgid build directory.
find "$stage" -type d -exec chmod 00755 {} +
tar --owner=0 --group=0 -C "$stage" -czf "$output_dir/WindTermRust-$version-$deb_arch-linux.tar.gz" usr

if command -v dpkg-deb >/dev/null; then
  mkdir -p "$stage/DEBIAN"
  chmod 00755 "$stage/DEBIAN"
  deps='libc6, libgcc-s1'
  if command -v dpkg-shlibdeps >/dev/null && [[ "$(uname -m)" == "$arch" ]]; then
    # Capture the minimum libc version required by this build.
    printf 'Source: windterm\n\nPackage: windterm\nArchitecture: any\n' > "$work/debian/control"
    deps=$(cd "$work" && dpkg-shlibdeps -O debian/windterm/usr/bin/windterm)
    deps=${deps#shlibs:Depends=}
  fi
  sed "s/@VERSION@/$version/g; s/@ARCH@/$deb_arch/g; s/@SHLIBS@/$deps/g" \
    packaging/deb/control > "$stage/DEBIAN/control"
  dpkg-deb --build --root-owner-group "$stage" "$output_dir/windterm_${version}_${deb_arch}.deb"
fi

if command -v rpmbuild >/dev/null; then
  rpm_top="$work/rpm"
  mkdir -p "$rpm_top"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
  install -m755 "$binary" "$rpm_top/SOURCES/windterm"
  install -m644 packaging/deb/windterm.desktop "$rpm_top/SOURCES/windterm.desktop"
  install -m644 "packaging/flatpak/$icon" "$rpm_top/SOURCES/windterm.svg"
  rpmbuild -bb packaging/rpm/windterm.spec --target "$arch" \
    --define "_topdir $rpm_top" --define "_tmppath $work" --define "windterm_version $version"
  rpm_file=$(find "$rpm_top/RPMS" -type f -name "windterm-$version-*.$arch.rpm" -print -quit)
  [[ -n "$rpm_file" ]] || { echo 'missing binary RPM' >&2; exit 1; }
  cp "$rpm_file" "$output_dir/windterm-$version-$arch.rpm"
fi

case "${BUILD_FLATPAK:-auto}" in
  0) exit 0 ;;
  auto) if ! command -v flatpak-builder >/dev/null || ! command -v flatpak >/dev/null; then exit 0; fi ;;
  1) ;;
  *) echo 'BUILD_FLATPAK must be auto, 0 or 1' >&2; exit 64 ;;
esac

# Keep the manifest's relative sources, builder state and OSTree repo private to this run.
install -Dm755 "$binary" "$work/flatpak/build/windterm"
install -Dm644 "packaging/flatpak/$icon" "$work/flatpak/$icon"
install -m644 packaging/flatpak/"$app_id".{yml,desktop,metainfo.xml} "$work/flatpak/"
cd "$work"
args=(--arch="$arch" --disable-rofiles-fuse --repo=repo --default-branch=stable)
if [[ -n "${FLATPAK_REMOTE:-}" ]]; then
  args+=(--user --install-deps-from="$FLATPAK_REMOTE" --assumeyes)
fi
flatpak-builder "${args[@]}" build-dir "flatpak/$app_id.yml"
flatpak build-bundle --arch="$arch" --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo \
  repo "$output_dir/WindTermRust-$version-$deb_arch.flatpak" "$app_id" stable
