#!/bin/sh
# Runs ./verify on a rev in a fresh clone on the Mac mini or Omarchy, over ssh with .env's login.
set -euf
cd "$(dirname "$0")/.."

fail() {
  echo "remote-check: $*" >&2
  exit 2
}

[ $# -ge 1 ] && [ $# -le 2 ] || fail "usage: scripts/remote-check.sh mac|linux [rev]"
case $1 in
mac) port_key=ELY_SSH_PORT_MAC ;;
linux) port_key=ELY_SSH_PORT_LINUX ;;
*) fail "usage: scripts/remote-check.sh mac|linux [rev]" ;;
esac
[ -f .env ] || fail ".env is missing at $PWD/.env"
env_file=$PWD/.env

# One key of .env, failing when it is missing or empty.
key() {
  value=$(sed -n "s/^$1=//p" "$env_file" | tr -d '\r')
  [ -n "$value" ] || fail ".env has no $1"
  printf '%s' "$value"
}

user=$(key ELY_SSH_USER)
host=$(key ELY_SSH_HOST)
port=$(key "$port_key")
key ELY_SSH_PASSWORD >/dev/null
commit=$(git rev-parse --verify "${2:-HEAD}^{commit}") || fail "${2:-HEAD} names no commit"

local_tmp=$(mktemp -d)
trap 'rm -rf "$local_tmp"' EXIT
trap 'exit 1' HUP INT TERM
askpass=$(mktemp "$local_tmp/askpass.XXXXXX")
# Fixed text: .env's path reaches the helper through the environment.
printf '%s\n' '#!/bin/sh' 'sed -n "s/^ELY_SSH_PASSWORD=//p" "$REMOTE_CHECK_ENV" | tr -d "\r"' >"$askpass"
chmod 700 "$askpass"

# A connection silent for 60 seconds, four unanswered keepalives 15 seconds apart, ends with exit 255.
remote() {
  REMOTE_CHECK_ENV=$env_file SSH_ASKPASS=$askpass SSH_ASKPASS_REQUIRE=force ssh \
    -o PreferredAuthentications=password -o PubkeyAuthentication=no -o NumberOfPasswordPrompts=1 \
    -o ConnectTimeout=15 -o ServerAliveInterval=15 -o ServerAliveCountMax=4 \
    -p "$port" "$user@$host" "$@"
}

echo "remote-check: $1 is $user@$host port $port; rev $commit"
reached=0
remote true </dev/null || reached=$?
[ "$reached" -eq 0 ] || fail "$1 is unreachable at $host port $port, or refused the login (ssh exit $reached)"

ref=refs/remote-check/$$
git update-ref "$ref" "$commit"
trap 'git update-ref -d "$ref"; rm -rf "$local_tmp"' EXIT
git bundle create -q "$local_tmp/rev.bundle" "$ref"

# Remote, from stdin's token, commit and bundle: a clone under /var/tmp, outside the app's temporary folders; verify's code stands.
script='set -eu
IFS= read -r token
IFS= read -r commit
case $token$commit in *[!0-9a-f-]* | "") echo "remote-check: no token and commit on stdin" >&2; exit 2 ;; esac
folder=$(mktemp -d "/var/tmp/elyterminal-check.$token.XXXXXX")
finish() {
  code=$?
  trap - EXIT
  if rm -rf "$folder"; then
    echo "remote-check: removed $folder"
  else
    echo "remote-check: the clone $folder stays, its removal failed" >&2
    [ "$code" -ne 0 ] || code=3
  fi
  exit "$code"
}
trap finish EXIT
trap "exit 129" HUP
trap "exit 130" INT
trap "exit 143" TERM
echo $$ >"$folder/pid"
echo "remote-check: cloning into $folder"
cat >"$folder/rev.bundle"
git init -q "$folder/repo"
cd "$folder/repo"
git fetch -q "$folder/rev.bundle" "refs/remote-check/*:refs/remote-check/*"
git checkout -q --detach "$commit"
version=$(cargo --version)
case $version in *huacnlee*) ;; *)
  echo "remote-check: the remote cargo is not huacnlee'"'"'s: $version" >&2
  exit 2 ;;
esac
case $(uname -s) in
Darwin)
  console=$(stat -f %Su /dev/console)
  [ "$console" = "$(id -un)" ] || {
    echo "remote-check: no Aqua session of $(id -un): the console user is $console" >&2
    exit 2
  } ;;
Linux)
  [ -S "${XDG_RUNTIME_DIR-}/${WAYLAND_DISPLAY-}" ] || {
    echo "remote-check: no Wayland session: ${XDG_RUNTIME_DIR-}/${WAYLAND_DISPLAY-} is no socket" >&2
    exit 2
  } ;;
esac
code=0
./verify || code=$?
exit "$code"'

# After a broken connection, from stdin's token: stops the run left on the host and removes its clone.
sweep='set -u
IFS= read -r token
case $token in *[!0-9-]* | "") echo "remote-check: no token on stdin" >&2; exit 2 ;; esac
tree() {
  echo "$1"
  for child in $(ps -A -o pid= -o ppid= | awk -v p="$1" "\$2 == p { print \$1 }"); do
    tree "$child"
  done
}
alive() {
  for p in $pids; do
    ! kill -0 "$p" 2>/dev/null || return 0
  done
  return 1
}
status=0
for folder in /var/tmp/elyterminal-check."$token".*; do
  [ -d "$folder" ] || continue
  pid=$(cat "$folder/pid" 2>/dev/null || true)
  pids=
  if [ -n "$pid" ] && ps -o command= -p "$pid" | grep -q elyterminal-check; then
    pids=$(tree "$pid")
    echo "remote-check: stopping the run left in $folder: $(echo $pids)"
    for p in $pids; do kill -TERM "$p" 2>/dev/null || true; done
    end=$(($(date +%s) + 10))
    while alive && [ "$(date +%s)" -lt "$end" ]; do sleep 0.2; done
    for p in $pids; do ! kill -0 "$p" 2>/dev/null || kill -KILL "$p"; done
  fi
  if rm -rf "$folder"; then
    echo "remote-check: removed $folder"
  else
    echo "remote-check: the clone $folder stays, its removal failed" >&2
    status=1
  fi
done
exit "$status"'

quote() {
  printf '%s' "$1" | sed "s/'/'\\\\''/g"
}
token=$$-$(date +%s)
code=0
{ printf '%s\n%s\n' "$token" "$commit"; cat "$local_tmp/rev.bundle"; } | remote "sh -c '$(quote "$script")' sh" || code=$?
if [ "$code" -eq 255 ]; then
  echo "remote-check: the ssh connection to $1 at $host port $port failed or stalled past 60 seconds (ssh exit 255); sweeping" >&2
  swept=0
  printf '%s\n' "$token" | remote "sh -c '$(quote "$sweep")' sh" || swept=$?
  [ "$swept" -eq 0 ] || echo "remote-check: the sweep on $1 failed (exit $swept); /var/tmp/elyterminal-check.$token.* may stay" >&2
  exit 2
fi
echo "remote-check: $1 exited $code"
exit "$code"
