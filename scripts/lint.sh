#!/bin/sh
# Full: 1000 lines, credentials by these patterns; partial: comments, versioned names, color literals.
set -euf
fail=0
IFS='
'
report() {
  printf '%s: %s at line %s\n' "$1" "$2" "$(printf '%s\n' "$3" | tr '\n' ' ')"
  fail=1
}
all=$(git -c core.quotepath=false ls-files -co --exclude-standard)
for f in $all; do
  case $f in '"'*) echo "$f: file name not supported"; fail=1; continue ;; esac
  [ -f "./$f" ] || continue
  s=0
  grep -Iq '' "./$f" || s=$?
  [ "$s" -le 1 ] || { echo "$f could not be read"; fail=1; continue; }
  [ "$s" -eq 0 ] || continue
  hit=$(grep -nE 'gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|AKIA[0-9A-Z]{16}|xox[abprs]-[A-Za-z0-9-]{10,}|sk-[A-Za-z0-9]{32,}' "./$f" | cut -d: -f1 || true)
  [ -z "$hit" ] || report "$f" "a credential" "$hit"
  case ${f##*/} in Cargo.lock | package-lock.json) continue ;; esac
  n=$(awk 'END { print NR }' "./$f")
  [ "$n" -le 1000 ] || { echo "$f has $n lines"; fail=1; }
  case $f in *.rs)
    hit=$(awk '/^[[:space:]]*\/\// {if(prev) print FNR; prev=1; next} {prev=0} /^[[:space:]]*\/\*/ {print FNR}' "./$f")
    [ -z "$hit" ] || report "$f" "a multi-line comment" "$hit"
    hit=$(grep -nE '^[[:space:]]*(pub(\([a-z: ]+\))?[[:space:]]+)?((async|const|unsafe|default|extern( "[^"]*")?)[[:space:]]+)*(fn|struct|enum|union|const|static|mod|trait|type|macro_rules!|let( mut)?)[[:space:]]+[A-Za-z_][A-Za-z0-9_]*(_[vV][0-9]+|[a-z]V[0-9]+)\b' "./$f" | cut -d: -f1 || true)
    [ -z "$hit" ] || report "$f" "a versioned name" "$hit"
    case $f in src/themes/*) ;; *)
      hit=$(grep -nE '\b(rgb|rgba)\(0x[0-9A-Fa-f_]{6,}\)|\bhsla\([0-9]' "./$f" | cut -d: -f1 || true)
      [ -z "$hit" ] || report "$f" "a color literal outside src/themes" "$hit" ;;
    esac ;;
  esac
done
exit $fail
