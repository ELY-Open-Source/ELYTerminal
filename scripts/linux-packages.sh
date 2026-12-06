#!/bin/sh
# One build, four packages; tools stay in the container.
set -eu
cd "$(dirname "$0")/.."
. scripts/linux-common.sh
case $(uname -m) in
    x86_64) ;;
    *) echo "linux-packages: DEB, RPM and AppImage require x86_64; use linux-tar.sh for ARM64" >&2; exit 1 ;;
esac
linux_image
linux_run_build <<'EOF'
. scripts/linux-common.sh
linux_build
for format in tar deb appimage rpm; do
    LINUX_BINARY=$pinned LINUX_SHA256=$pinned_sha256 "scripts/linux-$format.sh"
done
linux_version
cd target/release
sha256sum "ELYTerminal-$version-linux-x86_64.tar.gz" \
    "elyterminal_${version}_amd64.deb" \
    "ELYTerminal-$version-linux-x86_64.AppImage" \
    "elyterminal-$version-1.x86_64.rpm" \
    > "ELYTerminal-$version-linux-x86_64.sha256"
EOF
