#!/bin/bash
# Builds stremio-tv_<version>_<arch>.deb on Ubuntu 26.04, for the machine it runs on.
#   debian-tv/build.sh <build folder> <output folder>
# Needs: build-essential pkg-config libgtk-4-dev libadwaita-1-dev libwebkitgtk-6.0-dev
#        libmpv-dev gettext curl cargo rustc
# From an ARM machine for a PC: SYSROOT=<Ubuntu 26.04 amd64 folder with the libraries above and
# libstd-rust-dev> debian-tv/build.sh ...   (also needs gcc-x86-64-linux-gnu)
# The package is called stremio-tv and its app com.mattbothell.StremioTV.desktop. StreamTV
# tiles and updates go by those names: never change them.
set -euo pipefail
cd "$(dirname "$0")/.."
WORK="$1"; OUT="$2"
ID=com.mattbothell.StremioTV
VERSION="$(cat debian-tv/version)"
ARCH="$(dpkg --print-architecture)"
TARGET=()
BUILT=release
if [ -n "${SYSROOT:-}" ]; then
  ARCH=amd64
  T=x86_64-unknown-linux-gnu
  TARGET=(--target "$T")
  BUILT="$T/release"
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Clink-arg=--sysroot=$SYSROOT -L $(echo "$SYSROOT"/usr/lib/rust-*/lib/rustlib/$T/lib)"
  export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
  export PKG_CONFIG_LIBDIR="$SYSROOT/usr/lib/x86_64-linux-gnu/pkgconfig:$SYSROOT/usr/share/pkgconfig"
fi
export CARGO_TARGET_DIR="$WORK/target" SERVER_PATH="$WORK/server.js"
export GETTEXT_DIR="$WORK/locale" GSETTINGS_SCHEMA_DIR="$WORK/schemas" STREMIO_LOCALEDIR=/usr/share/locale
mkdir -p "$WORK" "$OUT"
cargo build --release --locked "${TARGET[@]}"
ROOT="$(mktemp -d "$WORK/pkg.XXXXXX")"
chmod 755 "$ROOT"
install -Dm755 "$CARGO_TARGET_DIR/$BUILT/stremio-linux-shell" "$ROOT/usr/lib/stremio-tv/stremio-tv"
install -Dm644 "$SERVER_PATH" "$ROOT/usr/lib/stremio-tv/server.js"
# The server only shows web pages from Stremio's own sites; add ours (the TV screens).
sed -i 's/webUIHosts = \[ "web.stremio.com",/webUIHosts = [ "mattbothell.github.io", "web.stremio.com",/' "$ROOT/usr/lib/stremio-tv/server.js"
grep -q 'webUIHosts = \[ "mattbothell.github.io",' "$ROOT/usr/lib/stremio-tv/server.js" || { echo "server.js changed: webUIHosts not found" >&2; exit 1; }
install -Dm644 debian-tv/version "$ROOT/usr/lib/stremio-tv/version"
install -Dm755 debian-tv/stremio-tv "$ROOT/usr/bin/stremio-tv"
install -Dm644 "data/$ID.desktop" "$ROOT/usr/share/applications/$ID.desktop"
install -Dm644 "data/icons/$ID.svg" "$ROOT/usr/share/icons/hicolor/scalable/apps/$ID.svg"
install -Dm644 "data/$ID.gschema.xml" "$ROOT/usr/share/glib-2.0/schemas/$ID.gschema.xml"
install -Dm644 LICENSE "$ROOT/usr/share/doc/stremio-tv/copyright"
mkdir -p "$ROOT/usr/share/locale" "$ROOT/DEBIAN"
cp -r "$GETTEXT_DIR/." "$ROOT/usr/share/locale/"
cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: stremio-tv
Version: $VERSION
Architecture: $ARCH
Maintainer: StreamTV <support@fieldhousetv.app>
Depends: libgtk-4-1, libadwaita-1-0, libwebkitgtk-6.0-4, libmpv2, libepoxy0, nodejs, ffmpeg, libglib2.0-bin
Section: video
Priority: optional
Description: Stremio for a TV and a remote
 A community fork of Stremio's Linux app. Not affiliated with Stremio.
CONTROL
dpkg-deb --root-owner-group --build "$ROOT" "$OUT/stremio-tv_${VERSION}_${ARCH}.deb"
