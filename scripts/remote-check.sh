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

local_tmp=
ref=
pipe=
cancelled=
# Every step runs whatever the others did; each failure is named, a non-zero code stays, a pass becomes 3.
finish() {
  code=$?
  trap - EXIT
  set +e
  exec 3>&-
  failed=
  if [ -n "$ref" ] && ! git update-ref -d "$ref"; then
    echo "remote-check: the ref $ref stays, its removal failed" >&2
    failed=yes
  fi
  if [ -n "$local_tmp" ] && ! rm -rf "$local_tmp"; then
    echo "remote-check: the folder $local_tmp stays, its removal failed" >&2
    failed=yes
  fi
  [ -z "$failed" ] || [ "$code" -ne 0 ] || code=3
  exit "$code"
}
trap finish EXIT

# The first signal closes the remote's input, which stops the run there; a second leaves at once.
cancel() {
  [ -z "$cancelled" ] && [ -n "$pipe" ] || exit "$1"
  cancelled=$1
  echo "remote-check: cancelled; closing $host's input, which stops the run there" >&2
  exec 3>&-
}
trap 'cancel 129' HUP
trap 'cancel 130' INT
trap 'cancel 143' TERM
trap '' PIPE

local_tmp=$(mktemp -d)
askpass=$(mktemp "$local_tmp/askpass.XXXXXX")
# Fixed text: .env's path reaches the helper through the environment.
printf '%s\n' '#!/bin/sh' 'sed -n "s/^ELY_SSH_PASSWORD=//p" "$REMOTE_CHECK_ENV" | tr -d "\r"' >"$askpass"
chmod 700 "$askpass"

# A connection silent for 60 seconds, four unanswered keepalives 15 seconds apart, ends with exit 255.
# With replace=exec, ssh takes the shell's place.
remote() {
  REMOTE_CHECK_ENV=$env_file SSH_ASKPASS=$askpass SSH_ASKPASS_REQUIRE=force ${replace-} ssh \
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
git bundle create -q "$local_tmp/rev.bundle" "$ref"
length=$(wc -c <"$local_tmp/rev.bundle" | tr -d ' ')

# Remote: a clone under /var/tmp, ended by verify, its input's close, a signal, its clock or its deadline, each held from its first line; its stdout is the receipt alone.
script='set -u
deadline=3600
signalled=
trap "signalled=HUP" HUP
trap "signalled=INT" INT
trap "signalled=TERM" TERM
trap "" PIPE
# The clock in whole seconds, as $t; a clock that fails is named.
clock() {
  t=$(date +%s) || {
    echo "remote-check: the clock failed: date exited $?" >&2
    return 1
  }
  case $t in "" | *[!0-9]*) echo "remote-check: the clock gave \"$t\", no seconds" >&2; return 1 ;; esac
}
clock || exit 2
now=$t
for old in /var/tmp/elyterminal-check.*; do
  [ -f "$old/ends" ] && [ "$(cat "$old/ends")" -lt $((now - 60)) ] 2>/dev/null || continue
  if rm -rf "$old"; then
    echo "remote-check: removed $old, left by a run past its deadline" >&2
  else
    echo "remote-check: $old, left by a run past its deadline, stays: its removal failed" >&2
  fi
done
folder=$(mktemp -d /var/tmp/elyterminal-check.XXXXXX) || exit 2
echo $((now + deadline)) >"$folder/ends" || {
  echo "remote-check: $folder/ends could not be written" >&2
  rm -rf "$folder"
  exit 2
}

# Reads stdin start to end: the header, the bundle, then nothing until its close; each step leaves a file the run watches.
reader() {
  IFS= read -r token && IFS= read -r commit && IFS= read -r length || {
    echo "remote-check: no header on stdin" >&2
    : >"$folder/input-closed"
    exit 0
  }
  case $token:$commit:$length in *[!0-9a-f:-]* | :* | *: | *::*) bad=yes ;; *) bad= ;; esac
  case $length in *[!0-9]*) bad=yes ;; esac
  if [ -n "$bad" ]; then
    echo "remote-check: a bad header on stdin" >&2
    : >"$folder/bad-header"
    exit 0
  fi
  printf "%s\n%s\n" "$token" "$commit" >"$folder/header.part" && mv "$folder/header.part" "$folder/header"
  echo "remote-check: cloning into $folder" >&2
  head -c "$length" >"$folder/rev.bundle"
  got=$(wc -c <"$folder/rev.bundle" | tr -d " ")
  if [ "$got" = "$length" ]; then
    : >"$folder/uploaded"
  else
    echo "remote-check: the bundle came short, $got of $length bytes" >&2
    : >"$folder/input-closed"
    exit 0
  fi
  cat >/dev/null
  : >"$folder/input-closed"
}

work() {
  set -e
  trap - PIPE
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
  exec ./verify
}

# This run'"'"'s live processes: its descendants, and its job'"'"'s group, which keeps what verify left behind; a scan that fails, or misses this shell, fails.
members() {
  ps -A -o pid= -o ppid= -o pgid= -o comm= >"$folder/ps" || {
    echo "remote-check: the process scan failed: ps exited $?" >&2
    return 1
  }
  pids=$(awk -v root=$$ -v group="$job" "
    { parent[\$1] = \$2; pg[\$1] = \$3; name[\$1] = \$4 }
    END {
      if (!(root in parent)) exit 3
      keep[root] = 1
      do {
        grew = 0
        for (p in parent) if (!(p in keep) && (parent[p] in keep) && !(parent[p] == root && name[p] ~ /(^|\/)ps\$/)) { keep[p] = 1; grew = 1 }
      } while (grew)
      for (p in parent) if (p != root && ((p in keep) || pg[p] == group)) print p
    }" "$folder/ps") || {
    echo "remote-check: the process scan failed: awk exited $? on what ps listed" >&2
    return 1
  }
}

# Waits $1 seconds, in scans 0.2 seconds apart, for this run'"'"'s processes to be gone: 0 gone, 1 still there, 2 the scan failed.
gone_within() {
  tries=$(($1 * 5))
  members || return 2
  while [ -n "$pids" ] && [ "$tries" -gt 0 ]; do
    sleep 0.2
    tries=$((tries - 1))
    members || return 2
  done
  [ -z "$pids" ]
}

stop_run() {
  members || { left=scan-failed; return; }
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null
  gone_within 10
  case $? in 0) return ;; 2) left=scan-failed; return ;; esac
  echo "remote-check: running 10 seconds after TERM, so killed:" $pids >&2
  kill -KILL $pids 2>/dev/null
  gone_within 5
  case $? in 0) return ;; 2) left=scan-failed; return ;; esac
  left=$(echo $pids | tr " " ,)
  echo "remote-check: still running after KILL:" >&2
  for p in $pids; do ps -o pid= -o command= -p "$p" >&2; done
}

token=- code=2 ended= left=none job=
exec 4<&0
reader <&4 >&2 &
# Every stop condition is read before work starts.
while :; do
  if [ -n "$signalled" ]; then ended=$signalled; break; fi
  if [ -n "$job" ] && ! kill -0 "$job" 2>/dev/null; then ended=finished; break; fi
  if [ -e "$folder/input-closed" ]; then ended=input-closed; break; fi
  if [ -e "$folder/bad-header" ]; then ended=bad-header; break; fi
  clock || { ended=clock-failed; break; }
  if [ "$t" -ge $((now + deadline)) ]; then ended=deadline; break; fi
  if [ -z "$job" ] && [ -e "$folder/uploaded" ]; then
    { IFS= read -r token && IFS= read -r commit; } <"$folder/header" || {
      echo "remote-check: $folder/header could not be read" >&2
      ended=bad-header
      break
    }
    set -m
    work </dev/null >&2 4<&- &
    job=$!
    set +m
  fi
  sleep 1
done
[ "$token" != - ] || [ ! -f "$folder/header" ] || IFS= read -r token <"$folder/header" || token=-
case $ended in
finished) wait "$job"; code=$? ;;
input-closed) echo "remote-check: the connection'"'"'s input closed; stopping the run" >&2 ;;
deadline) echo "remote-check: the run passed its deadline of $deadline seconds; stopping it" >&2 ;;
bad-header | clock-failed) ;;
*) echo "remote-check: SIG$ended; stopping the run" >&2 ;;
esac
stop_run
cd /
if rm -rf "$folder"; then
  clone=removed
  echo "remote-check: removed $folder" >&2
else
  clone=stays
  echo "remote-check: the clone $folder stays, its removal failed" >&2
fi
[ "$left$clone" = noneremoved ] || [ "$code" -ne 0 ] || code=3
# The one line on stdout.
echo "remote-check: receipt $token code=$code ended=$ended left=$left clone=$clone"
exit "$code"'
# The remote script's own bound, for the messages here.
deadline=$(printf '%s\n' "$script" | sed -n 's/^deadline=//p')
[ -n "$deadline" ] || fail "the remote script names no deadline"

quote() {
  printf '%s' "$1" | sed "s/'/'\\\\''/g"
}
# The local clock in whole seconds, as $now.
local_clock() {
  now=$(date +%s) || fail "the local clock failed: date exited $?"
  case $now in '' | *[!0-9]*) fail "the local clock gave \"$now\", no seconds" ;; esac
}
local_clock
started=$now
token=$$-$now
mkfifo "$local_tmp/input"
# The remote's stdout goes to the receipt file; what it says on stderr shows here.
(replace=exec remote "sh -c '$(quote "$script")' sh") <"$local_tmp/input" 2>&1 >"$local_tmp/receipt" &
pipe=$!
# The input stays open after the bundle; its close, this script's end, stops the run there.
exec 3>"$local_tmp/input"
{ printf '%s\n' "$token" "$commit" "$length" && cat "$local_tmp/rev.bundle"; } >&3 ||
  echo "remote-check: the bundle did not reach $1 whole" >&2
form="remote-check: receipt $token code=[0-9][0-9]* ended=[A-Za-z-][A-Za-z-]* left=[0-9a-z,-][0-9a-z,-]* clone=[a-z][a-z]*"
# Once the receipt is in, the input closes; 10 seconds on, or 2 minutes past the deadline, the connection is closed here.
seen=
while kill -0 "$pipe" 2>/dev/null; do
  local_clock
  if [ -z "$seen" ] && grep -qx "$form" "$local_tmp/receipt"; then
    exec 3>&-
    seen=$now
  fi
  if [ -n "$seen" ] && [ "$now" -ge $((seen + 10)) ]; then
    echo "remote-check: $1's connection stays open 10 seconds after its receipt, held by what the run left; closing it" >&2
    kill "$pipe"
    break
  fi
  if [ "$now" -ge $((started + deadline + 120)) ]; then
    echo "remote-check: no end from $1 2 minutes past its deadline of $deadline seconds; closing the connection" >&2
    kill "$pipe"
    break
  fi
  sleep 1 3>&-
done
exec 3>&-
ssh_code=0
wait "$pipe" || ssh_code=$?

# The receipt is the remote's whole stdout: one line of its form with this run's token.
lines=$(grep -c '' "$local_tmp/receipt") || [ "$lines" = 0 ] || fail "the receipt file from $1 could not be read"
receipt=
if [ "$lines" = 1 ] && grep -qx "$form" "$local_tmp/receipt"; then
  receipt=$(cat "$local_tmp/receipt")
  echo "$receipt"
elif [ "$lines" != 0 ]; then
  echo "remote-check: $1's stdout held $lines lines, not one receipt of this run ($token):" >&2
  cat "$local_tmp/receipt" >&2
fi
left="a run left on $1 stops itself when its input closes, or at its deadline of $deadline seconds"
if [ -n "$cancelled" ]; then
  case $receipt in
  '') echo "remote-check: no word from $1 that the run stopped; $left" >&2 ;;
  *" left=none clone=removed") echo "remote-check: $1 stopped the run" >&2 ;;
  *) echo "remote-check: $1 did not wholly stop the run: ${receipt#"remote-check: receipt $token "}" >&2 ;;
  esac
  exit "$cancelled"
fi
[ -n "$receipt" ] || fail "no result from $1 at $host port $port (ssh exit $ssh_code); $left"
code=${receipt#"remote-check: receipt $token code="}
code=${code%% *}
case $code in '' | *[!0-9]*) fail "the receipt from $1 holds no code: $receipt" ;; esac
echo "remote-check: $1 exited $code"
exit "$code"
