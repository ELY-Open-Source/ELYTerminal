#!/bin/sh
# dpkg-shlibdeps reads the release ELF, not the build dependency list.
set -eu
cd "$(dirname "$0")/.."
. scripts/linux-common.sh
linux_init x86_64
linux_require dpkg-deb dpkg-shlibdeps desktop-file-validate strip
package=$work/debian/elyterminal
linux_stage "$package"
strip --strip-unneeded "$package/usr/bin/elyterminal"
desktop-file-validate "$package/usr/share/applications/$id.desktop"
install -Dm644 packaging/linux/elyterminal.lintian-overrides \
    "$package/usr/share/lintian/overrides/elyterminal"
mkdir -p "$package/DEBIAN"
cat > "$work/debian/control" <<EOF
Source: elyterminal
Section: utils
Priority: optional
Maintainer: ELYTerminal contributors <noreply@github.com>
Build-Depends: debhelper-compat (= 13)

Package: elyterminal
Architecture: amd64
Description: Terminal on GPUI and Ely
EOF
depends=$(cd "$work" && dpkg-shlibdeps -O -edebian/elyterminal/usr/bin/elyterminal)
depends=${depends#shlibs:Depends=}
[ -n "$depends" ] || { echo "linux-deb: dpkg-shlibdeps returned no dependencies" >&2; exit 1; }
cat > "$work/changelog" <<EOF
elyterminal ($version) unstable; urgency=medium

  * Package the upstream release for Debian and Ubuntu.

 -- ELYTerminal contributors <noreply@github.com>  $(date -R -u)
EOF
gzip -9 -n -c "$work/changelog" > "$package/usr/share/doc/elyterminal/changelog.gz"
size=$(du -sk "$package/usr" | cut -f1)
cat > "$package/DEBIAN/control" <<EOF
Package: elyterminal
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: ELYTerminal contributors <noreply@github.com>
Installed-Size: $size
Depends: $depends, libwayland-client0, libwayland-egl1, libegl1, libvulkan1, git, curl, xdg-utils
Homepage: https://github.com/ELY-Open-Source/ELYTerminal
Description: Terminal on GPUI and Ely
 A GPU-rendered terminal with sessions, Git and file panels, shell integration
 and configurable appearance.
EOF
(cd "$package" && find usr -type f -exec md5sum {} +) > "$package/DEBIAN/md5sums"
# The desktop's default terminal: an x-terminal-emulator alternative, as Debian's terminals register.
cat > "$package/DEBIAN/postinst" <<'SCRIPT'
#!/bin/sh
set -e
case "$1" in configure|abort-upgrade|abort-deconfigure|abort-remove)
    update-alternatives --install /usr/bin/x-terminal-emulator x-terminal-emulator /usr/bin/elyterminal 20 ;;
esac
SCRIPT
# A deconfigure keeps the package and the user's choice of it; a downgrade may go to a release without these scripts.
cat > "$package/DEBIAN/prerm" <<SCRIPT
#!/bin/sh
set -e
case "\$1" in
remove) update-alternatives --remove x-terminal-emulator /usr/bin/elyterminal ;;
upgrade)
    if dpkg --compare-versions "\$2" lt "$version"; then
        update-alternatives --remove x-terminal-emulator /usr/bin/elyterminal
    fi
    ;;
esac
SCRIPT
chmod 755 "$package/DEBIAN/postinst" "$package/DEBIAN/prerm"
dpkg-deb --root-owner-group --build "$package" "$out/elyterminal_${version}_amd64.deb"
echo "linux-deb: the DEB holds the build stripped, other bytes than sha256 $pinned_sha256; its staged input matched"
