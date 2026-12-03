#!/bin/sh
# Pre-review gate: build rules plus house rules.
set -euf
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --quiet
fail=0
IFS='
'
all=$(git -c core.quotepath=false ls-files -co --exclude-standard)
for f in $all; do
  case $f in '"'*) echo "$f: file name not supported"; fail=1; continue ;; esac
  case ${f##*/} in Cargo.lock | package-lock.json) continue ;; esac
  [ -f "./$f" ] || continue
  s=0
  grep -Iq '' "./$f" || s=$?
  [ "$s" -le 1 ] || { echo "$f could not be read"; fail=1; continue; }
  [ "$s" -eq 0 ] || continue
  n=$(awk 'END { print NR }' "./$f")
  [ "$n" -le 1000 ] || { echo "$f has $n lines"; fail=1; }
  case $f in *.rs)
    multi=$(awk '/^[[:space:]]*\/\// {if(prev) print FILENAME":"FNR; prev=1; next} {prev=0}' "./$f")
    [ -z "$multi" ] || { echo "multi-line comments:"; echo "$multi"; fail=1; } ;;
  esac
done
exit $fail
