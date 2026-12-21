#!/usr/bin/env bash
# Build every release package into dist/:
#   Debian / Ubuntu  .deb        Fedora      .rpm
#   Arch Linux       .pkg.tar.zst
#   Any Linux        .AppImage
#   Windows          Setup .exe (installer) and a portable .zip
#
# The Linux binary is compiled inside an Ubuntu 22.04 container so it only needs
# glibc 2.35: it then runs on Ubuntu 22.04+, Debian 12+, current Fedora and Arch.
# The Windows build cross-compiles with MinGW in a Fedora container and packs the
# installer with NSIS. Windows builds also carry Mesa's software OpenGL renderer in a
# "software" folder; the game switches to it by itself when a PC has no OpenGL driver. Needs podman (or docker) and, for the .rpm, rpmbuild on the host.
# (The ALSA dependency lists libasound2t64 first: on Ubuntu 24.04 the plain
# "libasound2" name can be satisfied by an OSS shim the game cannot use.)
#
# Usage: packaging/build-packages.sh [linux|windows]   (default: both)
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ENGINE=$(command -v podman || command -v docker)
# hand files made inside a container back to you (rootless podman already maps root to you)
if [[ "$ENGINE" == *podman ]]; then OWNER=0:0; else OWNER="$(id -u):$(id -g)"; fi
WHAT=${1:-all}
# Mesa for Windows (https://github.com/pal1000/mesa-dist-win), the software renderer fallback
MESA_VERSION=26.3.1
MESA_SHA256=64e84cf13d67dd354640bf443ed0445e6a83afd06a5729f0750b3744d633b3f1
STAGE=target/pkg/stage
mkdir -p dist

linux() {
  rm -f dist/*"$VERSION"*.deb dist/*"$VERSION"*.rpm dist/*"$VERSION"*.pkg.tar.zst dist/*"$VERSION"*.AppImage
  rm -rf "$STAGE" target/pkg/rpm target/pkg/arch target/pkg/AppDir && mkdir -p "$STAGE"

  # 1. compile the binary in Ubuntu 22.04
  "$ENGINE" run --rm -v "$PWD":/src:Z -w /src docker.io/library/ubuntu:22.04 bash -euc '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq curl ca-certificates build-essential pkg-config libasound2-dev libudev-dev >/dev/null
    curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
    . "$HOME/.cargo/env"
    CARGO_TARGET_DIR=/src/target/pkg/build cargo build --release --locked
    cp /src/target/pkg/build/release/horizon-breaker /src/target/pkg/stage/
  '
  cp packaging/horizon-breaker.desktop packaging/horizon-breaker.png README.md LICENSE assets/FONT-LICENSE.txt "$STAGE"/

  # 2. .deb (assembled in a container that has dpkg-deb)
  "$ENGINE" run --rm -v "$PWD":/src:Z -w /src -e VERSION="$VERSION" docker.io/library/ubuntu:22.04 bash -euc '
    R=/tmp/deb; S=/src/target/pkg/stage
    install -Dm755 $S/horizon-breaker $R/usr/bin/horizon-breaker
    install -Dm644 $S/horizon-breaker.desktop $R/usr/share/applications/horizon-breaker.desktop
    install -Dm644 $S/horizon-breaker.png $R/usr/share/icons/hicolor/256x256/apps/horizon-breaker.png
    install -Dm644 $S/README.md $R/usr/share/doc/horizon-breaker/README.md
    { echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
      echo "Upstream-Name: horizon-breaker"
      echo "Source: https://github.com/techytj/horizon-breaker"
      echo; echo "Files: *"; echo "License: MIT"; echo; sed "s/^/ /; s/^ $/ ./" $S/LICENSE
      echo; echo "Files: NotoSans-Bold.ttf (built into the program)"; echo "License: OFL-1.1"; echo; sed "s/^/ /; s/^ $/ ./" $S/FONT-LICENSE.txt
    } > $R/usr/share/doc/horizon-breaker/copyright
    SIZE=$(du -sk $R/usr | cut -f1)
    mkdir -p $R/DEBIAN
    cat > $R/DEBIAN/control <<CTL
Package: horizon-breaker
Version: $VERSION
Section: games
Priority: optional
Architecture: amd64
Installed-Size: $SIZE
Depends: libc6 (>= 2.35), libasound2t64 (>= 1.0.16) | libasound2 (>= 1.0.16), libgl1, libx11-6, libxi6, libxkbcommon0, libudev1
Conflicts: horizon-breaker-2
Replaces: horizon-breaker-2
Maintainer: TechyTJ <https://github.com/techytj>
Homepage: https://github.com/techytj/horizon-breaker
Description: Marble-shooting puzzle game: match three, stop the chain
 Fire marbles into a rolling chain, match three or more of a colour to pop
 them, and stop the chain before it falls into the black hole. Sixty tracks and
 six bosses across six regions of space, plus Endless, time trial,
 one-life and boss run modes.
CTL
    dpkg-deb --root-owner-group --build $R /src/dist/horizon-breaker_${VERSION}_amd64.deb
  '

  # 3. .rpm from the same binary
  rpmbuild -bb packaging/horizon-breaker.spec \
    --define "_topdir $PWD/target/pkg/rpm" \
    --define "pkg_version $VERSION" \
    --define "stage $PWD/$STAGE" \
    --define "dist %{nil}"
  cp target/pkg/rpm/RPMS/x86_64/horizon-breaker-"$VERSION"-1.x86_64.rpm dist/

  # 4. Arch Linux package (makepkg must not run as root, so it runs as a build user)
  mkdir -p target/pkg/arch
  sed "s/@VERSION@/$VERSION/" packaging/arch/PKGBUILD > target/pkg/arch/PKGBUILD
  cp "$STAGE"/* target/pkg/arch/
  "$ENGINE" run --rm -v "$PWD":/src:Z -w /src/target/pkg/arch docker.io/library/archlinux:latest bash -euc '
    pacman -Sy --noconfirm --needed base-devel >/dev/null
    useradd -m builder && chown -R builder /src/target/pkg/arch
    su builder -c "PKGDEST=/src/target/pkg/arch makepkg --nodeps --noconfirm -f" >/dev/null
    chown -R '"$OWNER"' /src/target/pkg/arch
  '
  cp target/pkg/arch/horizon-breaker-"$VERSION"-1-x86_64.pkg.tar.zst dist/

  # 5. AppImage (appimagetool runs extracted, so no FUSE is needed in the container)
  "$ENGINE" run --rm -v "$PWD":/src:Z -w /src -e VERSION="$VERSION" docker.io/library/ubuntu:22.04 bash -euc '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq && apt-get install -y -qq curl ca-certificates file >/dev/null
    curl -sSfL -o /tmp/appimagetool https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x /tmp/appimagetool
    A=/src/target/pkg/AppDir; S=/src/target/pkg/stage
    install -Dm755 $S/horizon-breaker $A/usr/bin/horizon-breaker
    install -Dm644 $S/horizon-breaker.desktop $A/usr/share/applications/horizon-breaker.desktop
    install -Dm644 $S/horizon-breaker.png $A/usr/share/icons/hicolor/256x256/apps/horizon-breaker.png
    install -Dm644 $S/LICENSE $A/usr/share/doc/horizon-breaker/LICENSE
    install -Dm644 $S/FONT-LICENSE.txt $A/usr/share/doc/horizon-breaker/FONT-LICENSE.txt
    cp $S/horizon-breaker.desktop $S/horizon-breaker.png $A/
    ln -sf horizon-breaker.png $A/.DirIcon
    printf "#!/bin/sh\nHERE=\"\$(dirname \"\$(readlink -f \"\$0\")\")\"\nexec \"\$HERE/usr/bin/horizon-breaker\" \"\$@\"\n" > $A/AppRun
    chmod +x $A/AppRun
    APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 /tmp/appimagetool --no-appstream $A /src/dist/HorizonBreaker-${VERSION}-x86_64.AppImage >/dev/null
    chown '"$OWNER"' /src/dist/HorizonBreaker-${VERSION}-x86_64.AppImage
    rm -rf $A
  '
}

windows() {
  rm -f dist/*"$VERSION"*.exe dist/*"$VERSION"*.zip
  # 6. Windows: cross-compile with MinGW, then the NSIS installer and a portable zip
  "$ENGINE" run --rm -v "$PWD":/src:Z -w /src -e VERSION="$VERSION" registry.fedoraproject.org/fedora:latest bash -euc '
    dnf install -y -q --setopt=minrate=200k --setopt=timeout=15 gcc mingw64-gcc mingw64-winpthreads-static mingw32-nsis zip curl p7zip p7zip-plugins >/dev/null
    curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --target x86_64-pc-windows-gnu >/dev/null
    . "$HOME/.cargo/env"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
    CARGO_TARGET_DIR=/src/target/pkg/win cargo build --release --locked --target x86_64-pc-windows-gnu
    W=/src/target/pkg/winstage; rm -rf $W; mkdir -p $W
    cp /src/target/pkg/win/x86_64-pc-windows-gnu/release/horizon-breaker.exe $W/
    cp /src/packaging/horizon-breaker.ico $W/
    # the world songs sit once beside the game (both copies of the .exe read them from here)
    mkdir -p $W/music && cp /src/assets/music/*.ogg $W/music/
    sed "s/$/\r/" /src/LICENSE > $W/LICENSE.txt
    sed "s/$/\r/" /src/assets/FONT-LICENSE.txt > $W/FONT-LICENSE.txt
    sed "s/$/\r/" /src/README.md > $W/README.txt
    # software renderer fallback: Mesa (llvmpipe) for PCs and VMs without OpenGL.
    # Pinned release, checked against its SHA-256, cached between builds.
    M=/src/target/pkg/mesa; mkdir -p $M
    MESA=mesa3d-'"$MESA_VERSION"'-release-msvc.7z
    [ -f $M/$MESA ] || curl -sSfL -o $M/$MESA https://github.com/pal1000/mesa-dist-win/releases/download/'"$MESA_VERSION"'/$MESA
    echo "'"$MESA_SHA256"'  $M/$MESA" | sha256sum -c --quiet
    rm -rf $M/x && 7z x -y -o$M/x $M/$MESA x64/opengl32.dll x64/libgallium_wgl.dll >/dev/null
    mkdir -p $W/software
    cp $W/horizon-breaker.exe $M/x/x64/opengl32.dll $M/x/x64/libgallium_wgl.dll $W/software/
    sed "s/$/\r/" /src/packaging/windows/MESA-NOTICE.txt > $W/software/MESA-NOTICE.txt
    makensis -V2 -DVERSION=$VERSION -DSRC=$W -DOUT=/src/dist/HorizonBreaker-${VERSION}-Setup.exe /src/packaging/windows/installer.nsi
    (cd $W && zip -q -9 -r /src/dist/HorizonBreaker-${VERSION}-windows-portable.zip horizon-breaker.exe LICENSE.txt FONT-LICENSE.txt README.txt music software)
    chown -R '"$OWNER"' /src/dist /src/target/pkg/win /src/target/pkg/winstage
  '
}

case "$WHAT" in
  linux) linux ;;
  windows) windows ;;
  *) linux; windows ;;
esac
(cd dist && rm -f SHA256SUMS-"$VERSION".txt && sha256sum *"$VERSION"* > SHA256SUMS-"$VERSION".txt)
ls -l dist/
