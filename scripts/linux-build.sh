#!/bin/sh
# One release build on Ubuntu 22.04, with its receipt beside it for a later packaging run.
set -eu
cd "$(dirname "$0")/.."
. scripts/linux-common.sh
linux_image
linux_run_build <<'EOF'
. scripts/linux-common.sh
linux_build
EOF
