#!/usr/bin/env bash
set -euo pipefail
src=$(realpath "${1:?pasta do pacote}")
version=$(sed -n 's/^version = "\([0-9.]*\)"$/\1/p' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
root=$stage/root
mkdir -p "$root"/{opt/imhotep,usr/{bin,share/{applications,mime/packages,icons/hicolor/scalable/apps}}}
cp -a "$src/." "$root/opt/imhotep/"
touch "$root/opt/imhotep/engine/installed"
chmod -R a+rX "$root"
ln -s /opt/imhotep/imhotep "$root/usr/bin/imhotep"
cp packaging/imhotep.svg "$root/usr/share/icons/hicolor/scalable/apps/"
cat >"$root/usr/share/applications/imhotep.desktop" <<'DESKTOP'
[Desktop Entry]
Name=Imhotep
Type=Application
Exec=imhotep --open %f
Icon=imhotep
Terminal=false
Categories=Graphics;VectorGraphics;
MimeType=application/x-imhotep;
DESKTOP
cat >"$root/usr/share/mime/packages/imhotep.xml" <<'XML'
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info"><mime-type type="application/x-imhotep"><comment>Imhotep project</comment><glob pattern="*.imhotep"/></mime-type></mime-info>
XML
mkdir "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<CONTROL
Package: imhotep
Version: $version
Architecture: amd64
Maintainer: Imhotep <https://github.com/SENPedroVitor/Imhotep>
Depends: libc6 (>= 2.35), libxkbcommon0, libxkbcommon-x11-0, libx11-6
Recommends: python3-gi, gir1.2-webkit2-4.1
Description: Imhotep native canvas and MCP server
CONTROL
dpkg-deb -Zgzip -z3 --root-owner-group --build "$root" imhotep-linux-x64.deb
rm -r "$root/DEBIAN"
if [[ ${DEB_ONLY:-0} == 1 ]];then exit;fi
cat >"$stage/imhotep.spec" <<SPEC
%global __os_install_post %{nil}
Name: imhotep
Version: $version
Release: 1
Summary: Imhotep native canvas and MCP server
License: LicenseRef-Imhotep
AutoReqProv: no
Requires: glibc >= 2.35, libxkbcommon, libxkbcommon-x11, libX11
%description
Imhotep Studio for Linux.
%install
mkdir -p %{buildroot}
cp -a "$root/." %{buildroot}/
%files
/opt/imhotep
/usr/bin/imhotep
/usr/share/applications/imhotep.desktop
/usr/share/mime/packages/imhotep.xml
/usr/share/icons/hicolor/scalable/apps/imhotep.svg
SPEC
rpmbuild --define "_topdir $stage/rpm" -bb "$stage/imhotep.spec"
cp "$stage"/rpm/RPMS/x86_64/*.rpm imhotep-linux-x64.rpm
app=$root/opt/imhotep
cp "$root/usr/share/applications/imhotep.desktop" packaging/imhotep.svg "$app/"
ln -s imhotep "$app/AppRun"
curl -fsSL https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$stage/runtime"
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $stage/runtime" | sha256sum -c
mksquashfs "$app" "$stage/app.sqfs" -all-root -noappend -no-progress -comp gzip
cat "$stage/runtime" "$stage/app.sqfs" >imhotep-linux-x64.AppImage
chmod +x imhotep-linux-x64.AppImage
./imhotep-linux-x64.AppImage --appimage-extract-and-run --version
