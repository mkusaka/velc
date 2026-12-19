#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
src=${VELC_STRPTIME_SOURCE:-$root/crates/velc-strptime/src}
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
for t in partial pivot zone cursor;do
    file="$out/$t.rs"
    case "$t" in
    partial) old='(if yes{raw-adj}else{raw},yes)';new='(if yes{raw-adj}else{0},yes)' ;;
    pivot) old='Some(if year<=68{year+100}else{year})';new='Some(if year<=69{year+100}else{year})' ;;
    zone) old='(c as i64-48)*600';new='(c as i64-48)*60' ;;
    cursor) old='end.checked_sub(buffered-parsed)';new='end.checked_sub(parsed)' ;;
    esac
    python3 - "$src/standalone.rs" "$file" "$old" "$new" <<'PY'
import sys
from pathlib import Path
src,dst,old,new=sys.argv[1:]
s=Path(src).read_text();assert s.count(old)==1,(old,s.count(old))
Path(dst).write_text(s.replace(old,new))
PY
    if verus --no-cheating --compile --crate-name velc_strptime --crate-type lib --edition 2024 -Cpanic=abort --emit=obj "$file" -o "$file.o" >"$file.log" 2>&1;then
        echo "strptime $t mutation escaped" >&2;exit 1
    fi
    test ! -e "$file.o"
    grep -Fq 'postcondition not satisfied' "$file.log"
    printf 'rejected strptime %s mutation\n' "$t"
done
